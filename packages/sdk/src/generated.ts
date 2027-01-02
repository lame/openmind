// Made by `npm run gen`. Do not edit.
import type { Cents } from './cents.ts';

export interface paths {
    readonly "/api/instance": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * About this instance
         * @description The company's name, look and languages, and what this instance can do.
         */
        readonly get: operations["get_instance"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/book": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Book a private session
         * @description Books a free time for the person who asks, or for someone they look after, and takes the visit from a pass. A time that someone else took meanwhile is refused, with the closest ones that are free. Where it is paid at booking, whoever has no pass gets the state `held`: the time is kept for ten minutes. Then `start_checkout` with this `booking_id` and no lines pays what is due, and books it.
         */
        readonly post: operations["book_appointment"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/move": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Move my private session
         * @description Moves a private session of the person who asks, or of someone they look after, to another free time, until the last moment to cancel for free. The visit that paid for it stays with it.
         */
        readonly post: operations["move_appointment"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/options": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Private sessions
         * @description What can be booked privately: how long it takes, for how many, where, what it costs and with whom. `list_free_times` then says when.
         */
        readonly get: operations["list_appointment_options"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/requests/accept": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Take the offered time
         * @description Books the time that the studio offered, and takes the visit from a pass. Without one it is kept for ten minutes, as `book_appointment` says.
         */
        readonly post: operations["accept_offer"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/requests/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Ask for a private session
         * @description Asks the studio for a time, for the person who asks or for someone they look after. It holds nothing. The studio answers with a time that is kept for a day. Asking again for the same thing replaces what was asked before.
         */
        readonly post: operations["request_appointment"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/requests/withdraw": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Take a request back
         * @description Takes back what was asked for, or says no to the time that the studio offered.
         */
        readonly post: operations["withdraw_request"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/times": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Free times for a private session
         * @description When a private session can begin, with anyone or with one instructor, at most 31 days at once. Some times can only be asked for. Who signs in may see more, because some instructors take only people they know.
         */
        readonly get: operations["list_free_times"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/bookings/cancel": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Cancel my booking
         * @description Cancels a booking of the person who asks, or of someone they look after. Also leaves a waitlist, and turns down an offered place. After the studio's limit the visit may be used up.
         */
        readonly post: operations["cancel_booking"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/bookings/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change to another class
         * @description Changes a booked class of the person who asks, or of someone they look after, to another class of the same studio. Either both happen or neither. It costs nothing until the last moment to cancel for free, and then what a late cancel costs. `list_classes_to_change_to` says which classes fit, and what it costs.
         */
        readonly post: operations["change_class"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/bookings/change-to": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Classes to change to
         * @description The classes between two days to which a booked class can be changed now, and what the change costs. Each has a place, and is paid as the one before. At most 14 days at once.
         */
        readonly get: operations["list_classes_to_change_to"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/bookings/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Book a place
         * @description Books a place for the person who asks, or for someone they look after, and takes the visit from a pass. Also takes a place that was offered from the waitlist. When it is full it is refused, unless `wait` asks for a place in line.
         */
        readonly post: operations["book_session"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/bookings/fees": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What a late cancel costs
         * @description The fees of a studio for a late cancel and a missed visit, with their tax, and the card of the caller that they can be charged to if the caller agrees when booking.
         */
        readonly get: operations["get_fee_terms"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/bookings/options": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Can I book this?
         * @description Whether the person who asks, or someone they look after, can book a place now, which pass would be used, and until when it can be cancelled for free.
         */
        readonly get: operations["get_booking_options"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/browsers/note": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Count this browser
         * @description Counts one browser by its kind of connection, and by whether staff, a client or nobody signed in there. Nothing about the person or the browser is kept. Send it once a day from each browser: the same request again counts again.
         */
        readonly post: operations["note_browser"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/checkout/check": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Ask what became of a payment
         * @description Asks Stripe about the payment of an order of the caller. If it was paid, the caller has what they bought.
         */
        readonly post: operations["check_checkout"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/checkout/leave": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Give up buying
         * @description Gives up an order of the caller that is not paid. Its form takes no money any more. If it was paid just before, it stays paid.
         */
        readonly post: operations["leave_checkout"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/checkout/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Start to buy
         * @description Works out what the caller pays for visits, packs, memberships, courses, things and gift cards, less a discount code, and begins a payment by card. It holds for half an hour. A code that leaves nothing to pay works for one thing that is no membership, and that is bought at once. With `use_credit`, credit pays first. If it pays all, that is done at once too. If not, it is taken when the card has paid the rest. For a private session whose time is kept, send its `booking_id` and no lines: what is due, all of it or the deposit, is worked out here. Ask for the card form next. When it buys a membership, the page must say that the card is kept, and that all memberships the caller pays for there are charged to it from then on, also a bill that failed before.
         */
        readonly post: operations["start_checkout"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/courses": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The courses
         * @description The courses and workshops of a studio that have sessions to come, with how many can still join. `list_for_sale` says what they cost.
         */
        readonly get: operations["list_courses"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/flags/evaluate": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What the flags give a visitor
         * @description The variation and value of each flag for one visitor. Only flags that web pages may ask for, or all to a website's server that sends its key. One that is missing decides nothing, so the page shows what it has. Never use a flag of a page to guard something secret: anyone can read what it says.
         */
        readonly get: operations["evaluate_flags"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/flags/rules": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The rules of the flags, for a website's server
         * @description Everything a website's own server needs to decide the flags itself, without a question for each visitor. It is answered only to a server that sends its key in `Openmind-Site-Key`. A flag that asks who signed in, who is named in a segment, or for a pattern or a time stands in `asks`: ask `evaluate_flags` for it. The rules never belong in a page. The kit for servers does all of this.
         */
        readonly get: operations["get_flag_rules"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/flags/seen": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * What a flag gave was seen
         * @description Counts a visitor once in the test that came with the value of the flag, when it was on their screen. Say it again after they sign in, so that what they buy counts too.
         */
        readonly post: operations["note_flag_seen"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/flags/shown": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * How often a page showed its flags
         * @description Counts which variations a page showed, when the visitor leaves it. Nothing about the visitor is kept. The same request again counts again, so send it once. It decides nothing: it only tells the studio which flags are still in use.
         */
        readonly post: operations["note_flags_shown"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/flags/track": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Something happened that a test counts
         * @description Tells the running tests what a visitor did after they saw what a flag gave. It counts for each test that has a metric with this event. `order-paid` and `class-booked` come from Openmind itself.
         */
        readonly post: operations["track_flag_event"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/instructors": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Who teaches
         * @description The instructors that the company shows, in its order.
         */
        readonly get: operations["list_instructors"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/arrivals/note": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Say which link I came from
         * @description Remembers the marketing plan whose link brought the person who asks, so that the studio sees what the plan brought in.
         */
        readonly post: operations["note_arrival"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/bills": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * My open bills
         * @description What the caller still has to pay for private sessions, classes and fees, their own or of someone they pay for, the oldest first. Pay one with `pay_my_bill`. What is owed for a membership is with the membership.
         */
        readonly get: operations["list_my_bills"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/bookings": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * My bookings
         * @description What the person who asks, or someone they look after, has booked or waits for, and their last visits.
         */
        readonly get: operations["list_my_bookings"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/credit": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * My credit
         * @description What the person who asks has to spend, at each merchant, and how it came and went.
         */
        readonly get: operations["list_my_credit"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/family": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Those I look after
         * @description The people whom the person who asks looks after, such as their children, and whether they may book and pay for each.
         */
        readonly get: operations["get_my_family"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/memberships": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * My memberships
         * @description What the person who asks is a member of or pays for, or someone they look after. Only who pays sees what it costs.
         */
        readonly get: operations["list_my_memberships"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/memberships/pay": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Pay a bill
         * @description Begins to pay a bill of the caller by card, for a private session, a class or a fee, or for a period of a membership. Go on with it as with a checkout: on our own page in the card form, and on a website in the payment box. That is open for half an hour, and the bill is still owed after it. For a membership the page must say that the card is kept, and that the membership is charged to it from now on.
         */
        readonly post: operations["pay_my_bill"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/orders": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What I bought
         * @description The last 50 orders of the person who asks, or of someone they look after.
         */
        readonly get: operations["list_my_orders"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/passes": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * My passes
         * @description The passes of the person who asks, or of someone they look after, with the visits that are left.
         */
        readonly get: operations["list_my_passes"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/referrals": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Friends I bring
         * @description The code that the person who asks can pass on to friends, what it gives both of them, and how many friends came. It never says who they are.
         */
        readonly get: operations["my_referrals"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/referrals/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Get a code for friends
         * @description Gives the person who asks a code to pass on to friends, and a link that fills it in. Whoever has one keeps it.
         */
        readonly post: operations["start_referring"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/reminders": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * When I am reminded
         * @description How many hours before a visit the person who asks, or someone they look after, wants to be reminded by email.
         */
        readonly get: operations["get_my_reminders"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/reminders/set": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Choose when I am reminded
         * @description Sets how many hours before a visit the person who asks, or someone they look after, is reminded by email. Without a number, the studio decides.
         */
        readonly post: operations["set_my_reminders"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/requests": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What I asked for
         * @description The private sessions that the person who asks, or someone they look after, asked for, with what the studio offers.
         */
        readonly get: operations["list_my_requests"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/standing-times": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * My standing times
         * @description The private sessions that the person who asks, or someone they look after, has every week or every few weeks.
         */
        readonly get: operations["list_my_standing_times"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/update": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change my name
         * @description Replaces the name of the person who asks.
         */
        readonly post: operations["update_me"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/outages": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What does not work now
         * @description Which of cards, emails and texts do not work at the moment, because the service behind them gives no good answer, and since when. Empty when all is well. Booking, and paying with a pass or credit, go on. What was to be sent goes out by itself once the service is back.
         */
        readonly get: operations["get_outages"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/products": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What can be bought today
         * @description What clients can buy now, with today's price for everyone and for someone new. `tax_mode` says whether tax comes on top: `exclusive` adds it to the price, `inclusive` has it in the price.
         */
        readonly get: operations["list_for_sale"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/public/experiments/choose": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Which version to show
         * @description The version of a part of the site that this visitor sees. Once it was seen, always the same one. Nothing is chosen where no test was made; the page then shows what it has.
         */
        readonly get: operations["choose_version"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/public/experiments/goal": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * A visitor reached a goal
         * @description Counts the goal once for each test with this goal that the visitor saw before and in time.
         */
        readonly post: operations["note_goal_reached"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/public/experiments/seen": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * A tested part was seen
         * @description Counts a visitor once, when the tested part was on their screen. Say which version was shown.
         */
        readonly post: operations["note_version_seen"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/public/feeds/show": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Posts for a website
         * @description The newest posts of a feed with their pictures, for the studio's own website.
         */
        readonly get: operations["show_feed"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/public/sites/here": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What this page may do
         * @description Says which address the page that asks has for us, whether the studio wrote it down as its website, and what visitors may do there. Ask it when a call from a page fails without an answer.
         */
        readonly get: operations["get_site_here"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/public/snapshot": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Everything for a build
         * @description The facts for a website with the classes and courses of the next 60 days of every studio, in one answer, and ready schema.org data for search engines. For whatever builds the pages of a website. Everything in it is public.
         */
        readonly get: operations["get_snapshot"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/public/studio": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Facts for a website
         * @description The company, its studios, instructors, services, private sessions and today's prices, with their ids, for whoever builds a website for it. Everything in it is public.
         */
        readonly get: operations["get_site_facts"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/schedule": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The schedule
         * @description What a studio holds between two days, by time, with what was cancelled. At most 62 days at once.
         */
        readonly get: operations["get_schedule"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/services": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What the company offers
         * @description The classes, courses and private sessions there are, in every language they are described in.
         */
        readonly get: operations["list_services"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sites/session/end": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Sign out on a website
         * @description Ends the sign-in of the visitor on the website that asks, and what this browser keeps of it.
         */
        readonly post: operations["end_site_session"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sites/session/finish": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Sign in on a website
         * @description Signs a visitor in on the website that asks, with the emailed code or with what our page gave them. It opens only what a website may do for a client. Someone with a second factor is sent to our page.
         */
        readonly post: operations["finish_site_sign_in"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sites/session/renew": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Stay signed in on a website
         * @description Gives the page the next token, if this browser is still signed in on the website. It has to be asked with the browser's credentials, and works only where the website and this address are under the same name.
         */
        readonly post: operations["renew_site_session"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sites/session/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Ask for a code on a website
         * @description Sends a code to an email address, with which its owner signs in on the website that asks. The answer does not tell whether anyone has that address.
         */
        readonly post: operations["start_site_sign_in"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sites/session/who": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Who is signed in on a website
         * @description The name and level of the visitor who is signed in on the website, and how many forms they still have to fill in on our own pages.
         */
        readonly get: operations["get_site_visitor"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/studios": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The studios
         * @description The open studios with their addresses.
         */
        readonly get: operations["list_studios"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/studios/booking-rules": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The rules for bookings
         * @description When booking opens and closes, until when one can cancel for free, and how the waitlist works.
         */
        readonly get: operations["get_booking_rules"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/videos": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Videos to watch
         * @description The studio's videos that the caller can watch, and those that a membership or a pass would open. Someone who has not signed in sees only those for everyone.
         */
        readonly get: operations["list_videos"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/videos/watch": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Watch a video
         * @description The address of a player that shows this one video to the caller for a while. Ask when they press play, and show it in a frame.
         */
        readonly get: operations["watch_video"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/webinars": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Webinars to come
         * @description The studio's webinars that someone can sign up for, the next one first, each in all languages it is described in.
         */
        readonly get: operations["list_webinars"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/webinars/sign-up": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Sign up for a webinar
         * @description Takes a seat for someone, who gets their own link to the live room by email, and reminders before it starts. The answer never says whether the address had signed up before.
         */
        readonly post: operations["sign_up_for_webinar"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
}
export type webhooks = Record<string, never>;
export interface components {
    schemas: {
        /**
         * @description Takes the time that the studio offered. It is booked like any other. If the studio changed the
         *     offer meanwhile it is refused, so nobody says yes to a time they did not see.
         */
        readonly AcceptOffer: {
            /**
             * @description Without it, the best one.
             * @default null
             */
            readonly pass_id?: string | null;
            readonly request_id: string;
            /**
             * Format: uint32
             * @description Of the request, as it was read.
             */
            readonly version: number;
        };
        readonly Access: "everyone" | "chosen";
        readonly Address: {
            readonly city: string;
            /** @description Two letters, such as `US`. */
            readonly country: string;
            /** @description The street and number, and what else stands above the city. */
            readonly lines: readonly string[];
            /** @default  */
            readonly postal_code?: string;
            /**
             * @description A state or province, where addresses have one.
             * @default
             */
            readonly region?: string;
        };
        /**
         * @description The fees that stood beside the button when the person said yes to them, with their tax. Their
         *     saved card is never charged more than this by itself. Without a yes, a fee is a bill.
         */
        readonly AgreedFees: {
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             * @default null
             */
            readonly late_cancel?: Cents | null;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             * @default null
             */
            readonly no_show?: Cents | null;
        };
        /** @description The versions of the API this instance answers, both included. */
        readonly ApiVersions: {
            /** Format: uint16 */
            readonly newest: number;
            /** Format: uint16 */
            readonly oldest: number;
        };
        readonly AppointmentOptionInfo: {
            /** @description Tax is added to the price, and to the deposit. */
            readonly adds_tax: boolean;
            readonly appointment_option_id: string;
            readonly copy: {
                readonly [key: string]: components["schemas"]["OptionCopy"];
            };
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            /** @description For `deposit`: what is paid when it is booked, and when it is lost. */
            readonly deposit?: components["schemas"]["Deposit"] | null;
            readonly held_at: components["schemas"]["HeldAt"];
            /** @description Those that the company shows. */
            readonly instructors: readonly components["schemas"]["OptionInstructor"][];
            /** Format: uint32 */
            readonly minutes: number;
            readonly paid: components["schemas"]["PaidWhen"];
            /**
             * Format: uint16
             * @description For `invoice`: how many days there are to pay the bill.
             */
            readonly pay_days?: number | null;
            /** Format: uint16 */
            readonly people_max: number;
            /**
             * Format: cents
             * @description What everyone pays now for the whole session.
             */
            readonly price?: Cents | null;
            readonly service_id: string;
            /** @description Without it, nobody can pay on the web, so a client needs a pass where it is paid at booking. */
            readonly takes_cards: boolean;
            /**
             * Format: uint16
             * @description Visits it takes from a pass.
             */
            readonly uses: number;
            readonly way: components["schemas"]["Way"];
        };
        /** @description What clients can book or ask for. */
        readonly AppointmentOptions: {
            readonly items: readonly components["schemas"]["AppointmentOptionInfo"][];
        };
        readonly AppointmentRequested: {
            /** @description How long the studio has to answer. */
            readonly expires_at: string;
            readonly request_id: string;
        };
        /**
         * @description How someone takes part.
         * @enum {string}
         */
        readonly Attendance: "in_person" | "online";
        /** @description How money goes back to the client. */
        readonly BackTo: "cash" | "original" | "credit";
        readonly Bill: {
            /** @description Whether it can be paid by card now. Otherwise at the studio. */
            readonly by_card: boolean;
            readonly order: components["schemas"]["OrderInfo"];
        };
        readonly BillingInterval: {
            /** Format: uint8 */
            readonly count: number;
            /** @constant */
            readonly type: "weeks";
        } | {
            /** Format: uint8 */
            readonly count: number;
            /** @constant */
            readonly type: "months";
        } | {
            /** Format: uint8 */
            readonly count: number;
            /** @constant */
            readonly type: "years";
        };
        readonly Bills: {
            readonly items: readonly components["schemas"]["Bill"][];
        };
        /** @description Books a free time. The session and its place are made together, or not at all. */
        readonly BookAppointment: {
            /**
             * @description What they agreed to have charged to their card. Counts only on our own pages.
             * @default null
             */
            readonly agrees_to_fees?: components["schemas"]["AgreedFees"] | null;
            readonly appointment_option_id: string;
            /**
             * @description Where, if the option is held at the client's place. One of the client's own places.
             * @default null
             */
            readonly client_place_id?: string | null;
            /**
             * @description Nothing means anyone who is free.
             * @default null
             */
            readonly instructor_id?: string | null;
            /**
             * @description Without it, the best one.
             * @default null
             */
            readonly pass_id?: string | null;
            /**
             * @description Someone the caller looks after. Without it, the caller.
             * @default null
             */
            readonly person_id?: string | null;
            readonly starts_at: string;
            readonly studio_id: string;
        };
        readonly BookingCancelled: {
            /**
             * Format: cents
             * @description What they will be asked to pay for it, before tax that is added, unless the desk lets it
             *     pass.
             */
            readonly fee?: Cents | null;
            readonly state: components["schemas"]["BookingState"];
            /** @description The visit was given back to the pass it came from. */
            readonly visit_returned: boolean;
        };
        readonly BookingMade: {
            readonly booking_id: string;
            /** @description The place is kept until then: a held one for the payment, an offered one for a yes. */
            readonly kept_until?: string | null;
            readonly state: components["schemas"]["BookingState"];
        };
        readonly BookingOptions: {
            readonly booking_id?: string | null;
            /** @description The last moment to cancel for free. */
            readonly cancel_until: string;
            /** @description Whether a later cancel still uses up the visit. */
            readonly late_cancel_costs_visit: boolean;
            /**
             * @description Whoever has to pay now, has a place kept until they do, or needs a pass first: what they can
             *     buy by card that gives a pass for it. Their prices are in the list of products.
             */
            readonly offers: readonly string[];
            /** @description The first moment to book, when it is too early now. */
            readonly opens_at?: string | null;
            readonly outlook: components["schemas"]["Outlook"];
            /** @description The pass that would be used. */
            readonly pass_id?: string | null;
            /** @description Every pass of the person, and whether it can be used here. */
            readonly passes: readonly components["schemas"]["PassChoice"][];
            readonly problem?: components["schemas"]["ProblemCode"] | null;
            readonly state?: components["schemas"]["BookingState"] | null;
            /**
             * @description Whoever waits is booked as soon as a place is free, which uses a visit. Otherwise, and in the
             *     time in which a cancel is not free any more, they are asked first.
             */
            readonly waitlist_books: boolean;
        };
        readonly BookingRules: {
            /** @description Of the fees. */
            readonly currency: string;
            readonly rules: components["schemas"]["RuleSet"];
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        readonly Bookings: {
            /** @description The soonest first. What was cancelled late stays here until it is over. */
            readonly coming: readonly components["schemas"]["Visit"][];
            /** @description The latest first, at most 50. */
            readonly past: readonly components["schemas"]["Visit"][];
        };
        readonly BookingState: ("waitlisted" | "booked" | "cancelled" | "attended" | "no_show") | "held" | "offered" | "late_cancelled";
        /** @description Books a place, or takes one that was offered. Doing it twice books it once. */
        readonly BookSession: {
            /**
             * @description What they agreed to have charged to their card. Counts only on our own pages.
             * @default null
             */
            readonly agrees_to_fees?: components["schemas"]["AgreedFees"] | null;
            /**
             * @description Without it, in the room if there is one.
             * @default null
             */
            readonly attendance?: components["schemas"]["Attendance"] | null;
            /**
             * @description Without it, the best one: for this course, of a membership, then the first to end.
             * @default null
             */
            readonly pass_id?: string | null;
            /**
             * @description Someone the caller looks after. Without it, the caller.
             * @default null
             */
            readonly person_id?: string | null;
            readonly session_id: string;
            /**
             * @description Wait in line if it is full.
             * @default false
             */
            readonly wait?: boolean;
        };
        /** @description Opens our payment box in a frame of the website. */
        readonly BoxTicket: {
            /** @description The price and the ticket hold until then. */
            readonly ends_at: string;
            /** @description The address of the frame. What stands after `#` is the ticket for this one order. */
            readonly url: string;
        };
        /** @description How the company looks. Everything may be missing: the app has its own look. */
        readonly Brand: {
            /**
             * @description The main colour, such as `#336699`.
             * @default null
             */
            readonly color?: string | null;
        };
        /** @description A client who brought the buyer. */
        readonly BroughtBy: {
            readonly name: string;
            readonly person_id: string;
            /**
             * Format: cents
             * @description The credit that they were promised.
             */
            readonly reward: Cents;
            readonly state: components["schemas"]["ReferralState"];
        };
        /** @description What stays together in a draw. */
        readonly By: {
            /**
             * @description Everyone with the same value gets the same. Without it each key is drawn by itself.
             * @default null
             */
            readonly attribute?: string | null;
            readonly kind: string;
        };
        /**
         * @description Cancels a booking of the caller or of someone they look after. Also leaves a waitlist, and turns
         *     down an offered place.
         */
        readonly CancelBooking: {
            readonly booking_id: string;
        };
        readonly CardPayment: {
            readonly failure?: components["schemas"]["PaymentFailure"] | null;
            /** @description With `sent_back`, how far the money is on its way back. After `failed` it is tried again. */
            readonly money_back?: components["schemas"]["RefundState"] | null;
            readonly payment_id: string;
            readonly state: components["schemas"]["PaymentState"];
        };
        /**
         * @description Takes a booked class to another one of the same studio. Either both happen or neither. Until the
         *     last moment to cancel for free it costs nothing. After that it costs what a late cancel costs.
         */
        readonly ChangeClass: {
            /**
             * @description What they agreed to have charged to their card. Counts only on our own pages.
             * @default null
             */
            readonly agrees_to_fees?: components["schemas"]["AgreedFees"] | null;
            /**
             * @description Without it, as in the class they had.
             * @default null
             */
            readonly attendance?: components["schemas"]["Attendance"] | null;
            readonly booking_id: string;
            /** @description The class they want instead. */
            readonly session_id: string;
        };
        /** @description Asks what became of the payment. A page sends it when the card form says that it is done. */
        readonly CheckCheckout: {
            readonly order_id: string;
        };
        readonly Checkout: {
            /** @description From a website, while something is left to pay by card. No payment has begun yet. */
            readonly box?: components["schemas"]["BoxTicket"] | null;
            readonly order: components["schemas"]["OrderInfo"];
            /** @description Nothing for an order without a rest to pay by card. It is paid at once. */
            readonly payment?: components["schemas"]["CardPayment"] | null;
            /** @description The place that the order is for, if there is one. */
            readonly place?: components["schemas"]["PaidPlace"] | null;
        };
        readonly Chosen: {
            readonly key: string;
            /** @description The kind of thing the keys name, such as `visitor` or `person`. */
            readonly kind: string;
            /**
             * @description From then on they are treated like everyone else.
             * @default null
             */
            readonly until?: string | null;
            readonly variation: string;
        };
        readonly ChosenVersion: {
            readonly content: components["schemas"]["VersionContent"];
            readonly experiment_id: string;
            /** @description Whether to say when it was seen. */
            readonly is_counted: boolean;
            readonly name: string;
            readonly version_id: string;
        };
        readonly ClassChanged: {
            /** @description What became of the one before. */
            readonly before: components["schemas"]["BookingCancelled"];
            /** @description The booking of the new class. */
            readonly booking_id: string;
        };
        readonly ClassesToChangeTo: {
            /** @description Until then the change costs nothing. */
            readonly free_until: string;
            /** @description By time. Each has a place, and is paid as the class before. */
            readonly items: readonly components["schemas"]["ClassToChangeTo"][];
            /** @description What it costs now. Nothing while it is free. */
            readonly late?: components["schemas"]["LateCost"] | null;
            /** @description The studio's clock, which every `when` is of. */
            readonly time_zone: string;
        };
        readonly ClassToChangeTo: {
            /** @description As in the class before, if there is a place. To send with the change. */
            readonly attendance: components["schemas"]["Attendance"];
            /** @description The last moment to cancel it for free. */
            readonly cancel_until: string;
            /** @description Who it is with, if the company shows them. */
            readonly instructor_id?: string | null;
            /** @description The pass that pays for it. Nothing if they pay at the desk. */
            readonly pass_id?: string | null;
            readonly service_id: string;
            readonly session_id: string;
            readonly when: components["schemas"]["When"];
        };
        /** @description One question about the visitor. */
        readonly Clause: {
            /**
             * @description Such as `country`, or `/address/city` for something inside. `key`, `name` and `anonymous`
             *     are always there. Not used by `in_segment`.
             * @default
             */
            readonly attribute?: string;
            readonly is: components["schemas"]["Test"];
            /** @default visitor */
            readonly kind?: string;
            /**
             * @description Turns the answer around. Someone without the attribute never fits, either way.
             * @default false
             */
            readonly not?: boolean;
            /** @description One of them is enough. Up to 500, or 5 patterns. */
            readonly values: readonly unknown[];
        };
        /** @description Off the whole sale, before tax that is added. Of a membership only the first payment is cheaper. */
        readonly CodeOff: {
            readonly bps: number;
            /** @constant */
            readonly type: "percent";
        } | {
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly amount: Cents;
            /** @constant */
            readonly type: "amount";
        };
        /** @description The same for every address, whether somebody has it or not. */
        readonly CodeSent: {
            /** @description To send back with the code. */
            readonly challenge_id: string;
            /** Format: uint8 */
            readonly minutes: number;
        };
        /** @description A membership or a pass. */
        readonly ComesWith: {
            /** @description By language. */
            readonly name: {
                readonly [key: string]: string;
            };
            readonly product_id: string;
        };
        /** @description How a browser reached us. */
        readonly Connection: "post_quantum" | "older" | "unknown";
        readonly Courses: {
            readonly items: readonly components["schemas"]["PublicCourse"][];
            /** @description The studio's clock, which `day` and `time` are of. */
            readonly time_zone: string;
        };
        /**
         * @description Sessions it can be used for. What is left out means any, and all that is named must fit.
         *     A private session is covered only by a line that names its service, a tag of it, or its option.
         */
        readonly CoverageLine: {
            /**
             * @description Only this option of a private service, such as 60 minutes alone.
             * @default null
             */
            readonly appointment_option_id?: string | null;
            /**
             * @description Also the videos of these services.
             * @default false
             */
            readonly includes_video?: boolean;
            /** @default null */
            readonly service_id?: string | null;
            /**
             * @description Services with this tag.
             * @default null
             */
            readonly service_tag_id?: string | null;
            /** @default null */
            readonly studio_id?: string | null;
        };
        readonly CreditInfo: {
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            /** @description The old system still keeps it, so it cannot be spent here yet. */
            readonly followed: boolean;
            /**
             * Format: cents
             * @description What they can spend.
             */
            readonly left: Cents;
            readonly merchant_id: string;
            readonly merchant_name: string;
            /** @description The last 50, the newest first. */
            readonly moves: readonly components["schemas"]["CreditMoveInfo"][];
            /**
             * Format: cents
             * @description What stands still besides, because a bank took back the money that it came from.
             */
            readonly stopped: Cents;
            /** @description The studios where it can be spent. */
            readonly studio_ids: readonly string[];
            /** @description The clock of the merchant, such as `America/New_York`. */
            readonly time_zone: string;
        };
        readonly CreditMoveInfo: {
            /**
             * Format: cents
             * @description Below zero when it was spent or taken back.
             */
            readonly amount: Cents;
            readonly at: string;
            /** @description What staff wrote, for staff only. */
            readonly note?: string | null;
            readonly reason: components["schemas"]["CreditReason"];
        };
        /** @description Why the credit of a client changed. */
        readonly CreditReason: ("spent" | "refund" | "gift_card" | "import") | "given" | "referral";
        /** @description One for each merchant where they ever had some. Credit of one cannot be spent at another. */
        readonly Credits: {
            readonly items: readonly components["schemas"]["CreditInfo"][];
        };
        readonly CustomAmount: {
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly least: Cents;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly most: Cents;
        };
        /** @enum {string} */
        readonly Day: "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday";
        /** @description Where people take part. */
        readonly Delivery: ("in_person" | "online_one_to_one" | "online_group") | "hybrid";
        /** @description What is paid when it is booked. Whoever cancels in time gets it back. */
        readonly Deposit: {
            /**
             * Format: cents
             * @description If the session costs less, that is all there is to pay.
             */
            readonly amount: Cents;
            readonly kept: components["schemas"]["DepositKept"];
        };
        /** @description What happens to a deposit when the client cancels late or does not come. */
        readonly DepositKept: "late_or_no_show" | "never";
        /** @description Nothing more to say. */
        readonly Done: Record<string, never>;
        /** @description Signs the visitor out on this website. */
        readonly EndSiteSession: Record<string, never>;
        /** @description Where a flag is set. What is tried out in one never shows in the other. */
        readonly Environment: "live" | "test";
        /** @description What a visitor should do. The page says when it happened. */
        readonly ExperimentGoal: "schedule_seen" | "clicked";
        readonly Family: {
            /** @description Whether the caller may book and pay for them stands with each. */
            readonly items: readonly components["schemas"]["Guardianship"][];
        };
        readonly FeedLayout: "grid" | "row";
        readonly FeedPost: {
            /** @description What a screen reader says in place of the picture. May be empty. */
            readonly alt_text: string;
            /** @description The post at the network, or else the page of the channel. */
            readonly link?: string | null;
            /**
             * Format: uint32
             * @description How many pictures and clips the post has.
             */
            readonly media: number;
            /** @description Where anyone can load its first picture from. */
            readonly picture: string;
            readonly post_id: string;
            readonly posted_at: string;
            readonly text: string;
        };
        /** @description What a website shows. */
        readonly FeedShown: {
            /** @description The name of the page or profile. */
            readonly channel: string;
            /** @description The newest first. */
            readonly items: readonly components["schemas"]["FeedPost"][];
            readonly layout: components["schemas"]["FeedLayout"];
            /** @description Its page at the network. */
            readonly link?: string | null;
            readonly network: components["schemas"]["Network"];
        };
        /** @description Who pays a fee. */
        readonly FeeFor: "everyone" | "no_limit";
        readonly FeeTerms: {
            /**
             * @description The card of the caller that a fee can be charged to, if they agree. Nothing if they have
             *     none, or if someone else pays for this person.
             */
            readonly card?: components["schemas"]["SavedCard"] | null;
            readonly currency: string;
            readonly fee_for: components["schemas"]["FeeFor"];
            /** @description The caller pays, and not someone else who looks after this person. */
            readonly is_yours: boolean;
            /** @description With `booking_id`: what it costs in all to cancel that now. Nothing while it is free. */
            readonly late?: components["schemas"]["LateCost"] | null;
            /**
             * Format: cents
             * @description With its tax. Nothing if there is no such fee.
             */
            readonly late_cancel?: Cents | null;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly no_show?: Cents | null;
        };
        readonly FieldCode: ("missing" | "too_short" | "too_long" | "wrong_form") | "well_known" | "taken" | "shared_address";
        readonly FieldProblem: {
            readonly code: components["schemas"]["FieldCode"];
            readonly field: string;
        };
        /** @description What the visitor shows. */
        readonly FinishSiteSignIn: {
            readonly challenge_id: string;
            readonly code: string;
            /** @constant */
            readonly type: "code";
        } | {
            readonly grant_code: string;
            /** @constant */
            readonly type: "grant";
            /** @description The text whose `code_challenge` the person was sent with (RFC 7636). */
            readonly verifier: string;
        };
        /** @description What the server of a website decides flags by. */
        readonly FlagRules: {
            /**
             * @description The flags that only we can decide: ask `evaluate_flags` for these. One that is in neither
             *     decides nothing.
             */
            readonly asks: readonly string[];
            /** @description The key of the draws. With it one can tell what a visitor gets, so it stays on the server. */
            readonly draw_key: string;
            /** @description By the key of the flag. */
            readonly flags: {
                readonly [key: string]: components["schemas"]["RulesOfFlag"];
            };
            /** @description Those that these flags ask for. */
            readonly segments: {
                readonly [key: string]: components["schemas"]["Segment"];
            };
        };
        readonly FlagValue: {
            /** @description The test that counts this visitor. Tell `note_flag_seen` when the value is on their screen. */
            readonly flag_test_id?: string | null;
            readonly value: unknown;
            readonly variation: string;
        };
        /** @description What the flags give someone, for a page or an app that shows it. */
        readonly FlagValues: {
            /** @description By the key of the flag. One that is missing decides nothing: use what the page has. */
            readonly flags: {
                readonly [key: string]: components["schemas"]["FlagValue"];
            };
        };
        /** @description What can be bought today, as a website shows it. */
        readonly ForSale: {
            readonly items: readonly components["schemas"]["Offer"][];
            /**
             * @description Whether clients can pay by card online. If not, they can only buy what a code or their credit
             *     pays in full.
             */
            readonly takes_cards: boolean;
        };
        readonly FreeTimeInfo: {
            /** @description Who it would be with, if the company shows them. */
            readonly instructor_id?: string | null;
            /** @description `ask_first` when this time can only be asked for. */
            readonly way: components["schemas"]["Way"];
            readonly when: components["schemas"]["When"];
        };
        readonly FreeTimes: {
            readonly items: readonly components["schemas"]["FreeTimeInfo"][];
            /** @description The studio's clock, which every `when` is of. */
            readonly time_zone: string;
        };
        readonly FreezeInfo: {
            readonly from: string;
            readonly until: string;
        };
        readonly FreezePolicy: {
            /** @constant */
            readonly type: "never";
        } | {
            /** Format: uint16 */
            readonly count: number;
            /** @constant */
            readonly type: "days_in_a_year";
        };
        /** @description What the buyer gets once a line is paid. */
        readonly Fulfilment: {
            /** @constant */
            readonly type: "pass";
        } | {
            /** @constant */
            readonly type: "membership";
        } | {
            /** @constant */
            readonly type: "sign_up_fee";
        } | {
            /** @constant */
            readonly type: "course";
        } | {
            /** @constant */
            readonly type: "gift_card";
        } | {
            /** @constant */
            readonly type: "nothing";
        };
        /** @description One that was bought. Its code is asked for by itself, because it is as good as money. */
        readonly GiftCardInfo: {
            readonly gift_card_id: string;
            readonly last_day?: string | null;
            readonly state: components["schemas"]["GiftCardState"];
            /** @description The bank of the buyer took the money back. It is `void` until that is settled. */
            readonly stopped: boolean;
        };
        readonly GiftCardState: "active" | "used" | "void" | "expired";
        readonly Guardianship: {
            readonly can_book: boolean;
            readonly can_pay: boolean;
            readonly family_name: string;
            readonly given_name: string;
            /** @description The other of the two. */
            readonly person_id: string;
        };
        /** @description Where it is held. */
        readonly HeldAt: ("studio" | "online") | "client";
        readonly Instance: {
            readonly api: components["schemas"]["ApiVersions"];
            readonly brand: components["schemas"]["Brand"];
            /**
             * @description How this browser reached the instance. With an `older` connection a client should be told to
             *     update it, and whoever works here cannot sign in.
             */
            readonly connection: components["schemas"]["Connection"];
            /**
             * @description Whether the studio keeps this browser ready at its front desk. While nobody is at it, the app
             *     asks there for a name and a PIN.
             * @default false
             */
            readonly desk_computer?: boolean;
            /**
             * @description What this instance offers beyond the basics. An app hides what is not here, and ignores
             *     a word it does not know.
             */
            readonly features: readonly string[];
            /** @description The languages the company uses, its default one first. */
            readonly languages: readonly string[];
            /** @description The company's name. */
            readonly name: string;
            /** @description The other services that people can sign in with. */
            readonly sign_in_with: readonly components["schemas"]["OutsideService"][];
        };
        readonly InstructorCopy: {
            /** @default  */
            readonly description?: string;
            /** @description As clients know them. */
            readonly name: string;
            /** @default  */
            readonly summary?: string;
        };
        readonly InstructorInfo: {
            /** @description By language. */
            readonly copy: {
                readonly [key: string]: components["schemas"]["InstructorCopy"];
            };
            readonly person_id: string;
            /** @description Their part of a web address. */
            readonly slug: string;
        };
        readonly Instructors: {
            readonly items: readonly components["schemas"]["InstructorInfo"][];
        };
        readonly Lasts: {
            /** Format: uint16 */
            readonly count: number;
            /** @constant */
            readonly type: "days";
        } | {
            /** Format: uint8 */
            readonly count: number;
            /** @constant */
            readonly type: "months";
        } | {
            /** @constant */
            readonly type: "forever";
        };
        readonly LateCost: {
            /** @description Set where the loss is a fee. */
            readonly fee?: components["schemas"]["LateFee"] | null;
            readonly loss: components["schemas"]["LateLoss"];
        };
        readonly LateFee: {
            /**
             * Format: cents
             * @description With its tax.
             */
            readonly amount: Cents;
            readonly currency: string;
            /** @description When it is asked for. The studio can let it pass until then. Nothing once it is on a bill. */
            readonly due_at?: string | null;
        };
        /** @description What a late cancel takes. */
        readonly LateLoss: "nothing" | "visit" | "fee" | "deposit" | "price";
        /** @description After a late cancel. */
        readonly LateRule: "give_back" | "keep_use" | "fee";
        /** @description Gives up the order, so that its form takes no money any more. */
        readonly LeaveCheckout: {
            readonly order_id: string;
        };
        /** @description The level that counts for someone today. */
        readonly LevelNow: {
            readonly client_level_id: string;
            /** @description The last day it counts, if there is one. */
            readonly last_day?: string | null;
            readonly name: string;
        };
        readonly LiveCopy: {
            /**
             * @description Several lines, or empty.
             * @default
             */
            readonly description?: string;
            /**
             * @description An `https` address of something to read, which the guests of a webinar get afterwards.
             * @default null
             */
            readonly handout?: string | null;
            readonly title: string;
        };
        /** @description What a guest of a webinar can get who stays long enough: a pass, once in a lifetime. */
        readonly LiveGift: {
            /** @description Only for whoever agrees to news by email. */
            readonly needs_news: boolean;
            /** @description Only for whoever never booked or bought anything here. */
            readonly only_new: boolean;
            readonly product_id: string;
            /** @description Minutes, counted from the planned start. */
            readonly stays_for: number;
        };
        readonly LocationInfo: {
            readonly address: components["schemas"]["Address"];
            readonly location_id: string;
            readonly name: string;
            /**
             * Format: uint32
             * @description To send with its next change.
             */
            readonly version: number;
        };
        readonly MembershipInfo: {
            /** @description What it is charged to. Missing if there is none, and for who may not see the price. */
            readonly card?: components["schemas"]["SavedCard"] | null;
            /** @description The member agreed to stay until this day. */
            readonly committed_until?: string | null;
            /** @description The first day without it. */
            readonly end_on?: string | null;
            readonly every: components["schemas"]["BillingInterval"];
            /** @description A freeze that runs or is planned. */
            readonly freeze?: components["schemas"]["FreezeInfo"] | null;
            readonly freeze_policy: components["schemas"]["FreezePolicy"];
            /** @description Billing waits until someone looks at it. */
            readonly is_on_hold: boolean;
            readonly membership_id: string;
            /** @description By language. */
            readonly name: {
                readonly [key: string]: string;
            };
            /** @description The first day that is not paid for. */
            readonly next_bill_on: string;
            readonly owed: readonly components["schemas"]["OwedPeriod"][];
            readonly payer_id: string;
            readonly person_id: string;
            /**
             * Format: cents
             * @description For each period, before tax that is added. Missing for who may not see it.
             */
            readonly price?: Cents | null;
            readonly product_id: string;
            readonly started_on: string;
            readonly state: components["schemas"]["MembershipState"];
        };
        readonly Memberships: {
            readonly items: readonly components["schemas"]["MembershipInfo"][];
        };
        readonly MembershipState: ("active" | "frozen" | "ended") | "pending" | "past_due" | "ending";
        /** @description When someone does not come. */
        readonly MissedRule: "keep_use" | "give_back" | "fee" | "do_not_mark";
        /**
         * @description Moves a private session of the caller, or of someone they look after, to another free time.
         *     What was paid stays with it.
         */
        readonly MoveAppointment: {
            readonly booking_id: string;
            /**
             * @description Nothing means whoever it is with now.
             * @default null
             */
            readonly instructor_id?: string | null;
            readonly starts_at: string;
        };
        readonly MyReferral: {
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            readonly merchant_id: string;
            readonly merchant_name: string;
            /** @description Nothing while the offer is off. */
            readonly offer?: components["schemas"]["ReferralPromise"] | null;
            /**
             * Format: uint32
             * @description For how many the caller got credit.
             */
            readonly rewarded: number;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly rewards: Cents;
            /** @description The studios where the code works. */
            readonly studio_ids: readonly string[];
            /**
             * Format: uint32
             * @description For how many friends who bought something the reward is still to come. It never says who.
             */
            readonly waiting: number;
        };
        /** @description The caller's own code, and what became of it. */
        readonly MyReferrals: {
            /** @description Nothing until the caller has asked for one. */
            readonly code?: string | null;
            /** @description Who promises something now, and who did when the caller brought someone. */
            readonly items: readonly components["schemas"]["MyReferral"][];
            /** @description The page of prices with the code filled in. */
            readonly link?: string | null;
        };
        readonly Needed: {
            readonly flag: string;
            readonly variation: string;
        };
        /** @enum {string} */
        readonly Network: "instagram" | "facebook" | "google_business" | "tiktok" | "youtube" | "threads" | "pinterest" | "linkedin";
        /** @description The tags of the address a person came in with, told after they signed in. */
        readonly NoteArrival: {
            /** @description `utm_campaign`: the tag of a plan. Any other is left out. */
            readonly campaign: string;
            /** @description `utm_medium`, such as `social`. */
            readonly medium: string;
            /** @description `utm_source`, such as `instagram`. It counts as `other` when no link of the plan has it. */
            readonly source: string;
        };
        /** @description Counts this browser, once a day. We see ourselves what connection it has and who signed in. */
        readonly NoteBrowser: Record<string, never>;
        /** @description A visitor had on their screen what the flag gave them. */
        readonly NoteFlagSeen: {
            /** @description As it came with the value of the flag. */
            readonly flag_test_id: string;
            readonly variation: string;
            /**
             * @description The same random id as the flag was asked with. Not needed for someone who is signed in,
             *     where the flag draws by person.
             * @default null
             */
            readonly visitor?: string | null;
            /**
             * @description What the flag was asked with. Only what the test wants to know is kept.
             * @default null
             */
            readonly who?: components["schemas"]["Who"] | null;
        };
        /** @description How often the page showed each variation of each flag since it last said so. */
        readonly NoteFlagsShown: {
            readonly environment: components["schemas"]["Environment"];
            /**
             * @description By the key of the flag, and then of the variation. Up to 50 flags, and
             *     100 variations of all of them together.
             */
            readonly shown: {
                readonly [key: string]: {
                    readonly [key: string]: number;
                };
            };
        };
        readonly NoteGoalReached: {
            readonly goal: components["schemas"]["ExperimentGoal"];
            readonly visitor: string;
        };
        /** @description A visitor had the tested part on their screen. */
        readonly NoteVersionSeen: {
            readonly experiment_id: string;
            /**
             * @description The one that was shown. The shares may have moved since it was chosen, so without it a
             *     visitor can be counted for another one.
             * @default null
             */
            readonly version_id?: string | null;
            /** @description A random id that the site made for this browser, of 16 to 64 letters, digits and dashes. */
            readonly visitor: string;
        };
        readonly Offer: {
            readonly copy: {
                readonly [key: string]: components["schemas"]["ProductCopy"];
            };
            readonly coverage: readonly components["schemas"]["CoverageLine"][];
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            readonly merchant_id: string;
            /**
             * Format: cents
             * @description What someone new pays, where that is less.
             */
            readonly new_client_price?: Cents | null;
            /**
             * Format: cents
             * @description What everyone pays now. Nothing for a gift card, whose buyer chooses the amount, and nothing
             *     for what only new clients can buy, or only people with some tag.
             */
            readonly price?: Cents | null;
            readonly product_id: string;
            /** @description Whether tax is added to these prices, or is in them already. */
            readonly tax_mode: components["schemas"]["TaxMode"];
            /**
             * Format: uint32
             * @description The tax of today, in millionths: 8.875% is 88750. Zero when none is due.
             */
            readonly tax_rate_millionths: number;
            readonly terms: components["schemas"]["ProductTerms"];
        };
        /** @description A time that the studio keeps for the client. */
        readonly OfferedTime: {
            /** @description Who it would be with, if the company shows them. */
            readonly instructor_id?: string | null;
            /** @description The studio's clock, which `when` is of. */
            readonly time_zone: string;
            readonly when: components["schemas"]["When"];
        };
        readonly OptionCopy: {
            /** @description Such as "60 minutes". */
            readonly name: string;
            /**
             * @description One or two sentences for a list.
             * @default
             */
            readonly summary?: string;
        };
        readonly OptionInstructor: {
            readonly instructor_id: string;
            /**
             * Format: cents
             * @description What it costs with them, where that differs.
             */
            readonly own_price?: Cents | null;
        };
        readonly OrderInfo: {
            /** @description Sold by staff, and not bought on the web or billed by itself. */
            readonly at_desk: boolean;
            /** @description The client whose code it was. Only where staff look at this one sale. */
            readonly brought_by?: components["schemas"]["BroughtBy"] | null;
            readonly buyer_id?: string | null;
            readonly buyer_name?: string | null;
            readonly created_at: string;
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly discount: Cents;
            readonly lines: readonly components["schemas"]["OrderLineInfo"][];
            /**
             * Format: int64
             * @description The one to say aloud.
             */
            readonly number: number;
            readonly order_id: string;
            readonly paid_at?: string | null;
            /** @description The last day to pay a bill. */
            readonly pay_by?: string | null;
            readonly payments: readonly components["schemas"]["PaymentInfo"][];
            readonly refunds: readonly components["schemas"]["RefundInfo"][];
            /** @description When the private session or class begins that it is the bill of. */
            readonly session_at?: string | null;
            /** @description Set when it began on a website of the studio. */
            readonly site?: components["schemas"]["OrderSite"] | null;
            readonly state: components["schemas"]["OrderState"];
            /**
             * Format: uint32
             * @description How many visits to come use what a payment paid for that a bank took back. They stay until
             *     someone cancels them.
             */
            readonly still_booked: number;
            readonly studio_id: string;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly subtotal: Cents;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly tax: Cents;
            /** @description The clock of the studio, such as `America/New_York`. */
            readonly time_zone: string;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly tip: Cents;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly tip_refunded: Cents;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly total: Cents;
        };
        readonly OrderLineInfo: {
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly discount: Cents;
            readonly for_person_id?: string | null;
            /** @description The gift card it gave. */
            readonly gift_card?: components["schemas"]["GiftCardInfo"] | null;
            /** @description Tells a membership from signing up for it, which have the same name. */
            readonly gives: components["schemas"]["Fulfilment"];
            /** @description By language. */
            readonly name: {
                readonly [key: string]: string;
            };
            readonly order_line_id: string;
            /** @description The pass it gave. */
            readonly pass_id?: string | null;
            readonly product_id: string;
            /** Format: uint32 */
            readonly quantity: number;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly refunded: Cents;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly tax: Cents;
            /**
             * Format: cents
             * @description With tax.
             */
            readonly total: Cents;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly unit: Cents;
        };
        readonly Orders: {
            readonly items: readonly components["schemas"]["OrderInfo"][];
        };
        readonly OrderSite: {
            /** @description What the website wrote with it, for itself. */
            readonly data: {
                readonly [key: string]: string;
            };
            readonly site_id: string;
        };
        /** @enum {string} */
        readonly OrderState: "open" | "awaiting_payment" | "paid" | "part_refunded" | "refunded" | "void";
        readonly Outage: {
            readonly since: string;
            readonly what: components["schemas"]["Stopped"];
        };
        readonly Outages: {
            /** @description Empty when all is well. */
            readonly items: readonly components["schemas"]["Outage"][];
        };
        /** @description What booking would do now. */
        readonly Outlook: ("uses_pass" | "pay_at_desk" | "pay_now") | "can_wait" | "booked" | "not_possible";
        readonly OutsideService: {
            readonly name: string;
            readonly provider: components["schemas"]["Provider"];
        };
        /** @description A period that is not paid. */
        readonly OwedPeriod: {
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            /** @description What became of the last try by card. */
            readonly failure?: components["schemas"]["PaymentFailure"] | null;
            readonly from: string;
            /** @description When the saved card is charged again. */
            readonly next_try_at?: string | null;
            readonly order_id: string;
            /**
             * Format: cents
             * @description With tax.
             */
            readonly total: Cents;
        };
        /**
         * @description Whether clients say by themselves that they are there, from a tag or a code at the desk.
         * @enum {string}
         */
        readonly OwnCheckIn: "off" | "on";
        /**
         * @description A place in a class that an order is for, as it is now. An order can be paid and the place be
         *     gone: then they have the pass, and the page must say so.
         */
        readonly PaidPlace: {
            readonly booking_id: string;
            /**
             * @description The order is what is due for this private session. If it can not be booked any more when the
             *     money comes, the money goes back. Anything else that was bought stays theirs.
             */
            readonly for_this_alone: boolean;
            /** @description While it is only kept. The order itself can be paid for longer. */
            readonly kept_until?: string | null;
            readonly session_id: string;
            readonly state: components["schemas"]["BookingState"];
        };
        /** @description When it is paid. */
        readonly PaidWhen: "at_booking" | "deposit" | "after" | "invoice";
        readonly Param: number | string;
        readonly PassChoice: {
            readonly pass: components["schemas"]["PassInfo"];
            /** @description Why it cannot be used. Nothing when it can. */
            readonly problem?: components["schemas"]["PassProblem"] | null;
        };
        readonly Passes: {
            readonly items: readonly components["schemas"]["PassInfo"][];
        };
        readonly PassInfo: {
            /** @description The old system still keeps it, so it pays for nothing here yet. */
            readonly followed: boolean;
            /**
             * @description The first good day, while that is still to come. A member has the pass of the next period
             *     ahead of it.
             */
            readonly from?: string | null;
            /**
             * Format: uint32
             * @description Visits it had at first.
             */
            readonly granted?: number | null;
            /**
             * Format: uint32
             * @description Visits left. Nothing when there is no limit.
             */
            readonly left?: number | null;
            /** @description By language. */
            readonly name: {
                readonly [key: string]: string;
            };
            /** @description It follows the membership, so it is not changed by itself. */
            readonly of_membership: boolean;
            readonly pass_id: string;
            readonly state: components["schemas"]["PassState"];
            /** @description The bank of whoever bought it took the money back. It pays for nothing until that is settled. */
            readonly stopped: boolean;
            /** @description The last good day, once it is known. */
            readonly until?: string | null;
        };
        /** @description Why a pass cannot be used for a session. */
        readonly PassProblem: {
            readonly not_active: components["schemas"]["PassState"];
        } | "not_for_this" | {
            readonly starts_on: string;
        } | {
            readonly ended_on: string;
        } | {
            readonly too_few_uses: {
                /** Format: uint32 */
                readonly left: number;
            };
        };
        readonly PassState: ("active" | "expired") | "paused" | "void";
        readonly Payment: ("pass" | "order") | "deposit" | "bill" | "open" | "not_needed";
        /** @description Why no money came. */
        readonly PaymentFailure: "declined" | "declined_for_good" | "needs_person" | "not_taken" | "given_up" | "sent_back" | "reader_off" | "reader_busy" | "not_known";
        readonly PaymentInfo: {
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly amount: Cents;
            /**
             * Format: cents
             * @description What was paid back in Stripe's own pages, and not here. It is not in `refunded`, and cannot
             *     be paid back once more.
             */
            readonly paid_back_there: Cents;
            readonly payment_id: string;
            /**
             * Format: cents
             * @description Also what is still on its way back.
             */
            readonly refunded: Cents;
            /**
             * @description What it paid for and is not used stands still, until the bank gives the money back or staff
             *     settle it.
             */
            readonly stopped: boolean;
            /**
             * Format: cents
             * @description What the bank of the client took back. It cannot be paid back once more.
             */
            readonly taken_back: Cents;
            readonly with: components["schemas"]["Tender"];
        };
        readonly PaymentState: ("starting" | "processing" | "cancelling" | "succeeded" | "failed" | "cancelled") | "needs_client" | "uncertain";
        /** @description Begins to pay a bill of a membership in the card form. The card is kept for the next ones. */
        readonly PayMyBill: {
            readonly order_id: string;
        };
        readonly Problem: {
            readonly code: components["schemas"]["ProblemCode"];
            /** @description For a form: which fields are wrong, and why. */
            readonly fields?: readonly components["schemas"]["FieldProblem"][];
            /** @description Facts for the sentence, such as numbers, days and ids. */
            readonly params?: {
                readonly [key: string]: components["schemas"]["Param"];
            };
            /** @description Names this failure in the logs. */
            readonly reference: string;
            /**
             * Format: uint16
             * @description The HTTP status of this answer.
             */
            readonly status: number;
        };
        /** @description New codes may be added. An app that does not know one shows a general sentence. */
        readonly ProblemCode: ("unreadable_request" | "too_large" | "wrong_fields" | "needs_idempotency_key" | "needs_sign_in" | "not_allowed" | "not_found" | "changed_meanwhile" | "too_many_requests" | "unavailable") | "key_used_before" | "needs_fresh_sign_in" | "needs_strong_sign_in" | "needs_second_factor" | "sign_in_blocked" | "needs_person" | "on_our_pages_only" | "origin_not_listed" | "site_key_over" | "turned_off_here" | "not_in_try_out" | "wrong_code" | "code_over" | "wrong_password" | "shown_once" | "use_email_code" | "already_there" | "too_many_addresses" | "address_taken" | "unknown_program" | "last_owner" | "last_second_factor" | "wrong_moment" | "does_not_fit" | "needs_robot_check" | "post_not_ready" | "daily_limit" | "in_use" | "cannot_join" | "not_settled" | "room_taken" | "instructor_taken" | "clock_change" | "time_taken" | "someone_said_yes" | "ask_first" | "not_open" | "not_open_yet" | "booking_closed" | "session_full" | "no_usable_pass" | "pass_frozen" | "pass_stopped" | "course_only" | "already_joined" | "booked_elsewhere" | "not_live" | "needs_second_person" | "no_cards" | "reader_at_work" | "no_marketing_email" | "no_postal_address" | "their_own_no" | "unknown_discount" | "discount_over" | "discount_used" | "only_new_clients" | "code_gives_nothing" | "discount_not_for_this" | "unknown_gift_card" | "gift_card_over" | "two_currencies" | "needs_review" | "already_set_up" | "not_set_up" | "service_unavailable" | "rights_not_given" | "app_not_registered" | "not_set_up_here" | "no_room_for_video" | "studio_read_only" | "studio_closed" | "moving" | "moved" | "old_connection";
        readonly ProductCopy: {
            readonly name: string;
            /**
             * @description One or two sentences for a list.
             * @default
             */
            readonly summary?: string;
        };
        /**
         * @description What the buyer gets. An agreement is copied when it is made, so a later change of the product
         *     changes nothing for those who bought it.
         */
        readonly ProductTerms: {
            /** @constant */
            readonly type: "drop_in";
            readonly valid: components["schemas"]["Validity"];
        } | {
            /** @constant */
            readonly type: "pack";
            /** Format: uint16 */
            readonly uses: number;
            readonly valid: components["schemas"]["Validity"];
        } | {
            /**
             * Format: uint8
             * @description Months the member agrees to stay.
             */
            readonly commitment?: number | null;
            readonly every: components["schemas"]["BillingInterval"];
            readonly freeze: components["schemas"]["FreezePolicy"];
            /**
             * Format: uint16
             * @description Unused visits that move on to the next period, at most.
             */
            readonly rollover?: number | null;
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly sign_up_fee: Cents;
            /** @constant */
            readonly type: "membership";
            readonly uses: components["schemas"]["UsesPerPeriod"];
        } | {
            readonly run: string;
            /** @constant */
            readonly type: "course";
        } | {
            /** @description Amounts to choose from. */
            readonly choices: readonly Cents[];
            /** @description Any amount between these two. */
            readonly custom?: components["schemas"]["CustomAmount"] | null;
            readonly lasts: components["schemas"]["Lasts"];
            /** @constant */
            readonly type: "gift_card";
        } | {
            /** @constant */
            readonly type: "retail";
        } | {
            /** @constant */
            readonly type: "fee";
        } | {
            /** Format: uint16 */
            readonly minutes: number;
            /** @constant */
            readonly type: "rental";
        };
        /**
         * @description A new one is a line here, and what it is in [`Provider::facts`].
         * @enum {string}
         */
        readonly Provider: "google" | "apple";
        readonly PublicCourse: {
            readonly course_run_id: string;
            readonly join_until: string;
            /**
             * Format: uint32
             * @description How many can still join. Zero once it is too late.
             */
            readonly places_left: number;
            readonly service_id: string;
            readonly sessions: readonly components["schemas"]["PublicCourseSession"][];
            /** @description Whether a single session can be booked as well. */
            readonly single_visits: boolean;
        };
        readonly PublicCourseSession: {
            readonly cancelled: boolean;
            readonly session_id: string;
            readonly when: components["schemas"]["When"];
        };
        /** @description Only what happened to which ids. Whoever hears of it reads the rest with a key of its own. */
        readonly PublicEvent: {
            readonly at: string;
            /** @description The same each time this is told. */
            readonly id: string;
            /** @description Such as `booking_id`, `session_id` and `person_id`. */
            readonly ids: {
                readonly [key: string]: string;
            };
            readonly kind: components["schemas"]["PublicEventKind"];
            /**
             * Format: int64
             * @description Later ones have higher numbers. Some numbers are missing.
             */
            readonly seq: number;
            /** @description What the website wrote with the order. */
            readonly site_data?: {
                readonly [key: string]: string;
            } | null;
            /**
             * @description Of a booking: `held`, `waitlisted`, `offered`, `booked`, `cancelled`, `late_cancelled`,
             *     `attended` or `no_show`. As it was then: it may have moved on. Of a refund:
             *     `failed`, or nothing.
             */
            readonly state?: string | null;
        };
        /** @description More may come. A receiver passes over a kind that it does not know. */
        readonly PublicEventKind: "order.paid" | "booking.changed" | "class.changed" | "order.refunded" | "offer.changed" | "person.erased";
        /** @description One time as everyone sees it. */
        readonly PublicSession: {
            /** @description Shown, so nobody comes for nothing. */
            readonly cancelled: boolean;
            /** @description The course it is a part of. `list_courses` says whether it can be booked by itself. */
            readonly course_run_id?: string | null;
            /** @description Missing while nobody was chosen, or when they do not want to be public. */
            readonly instructor_id?: string | null;
            readonly online: boolean;
            /** Format: uint32 */
            readonly online_places_left: number;
            /**
             * Format: uint32
             * @description Places left in the room.
             */
            readonly places_left: number;
            readonly room?: string | null;
            readonly service_id: string;
            readonly session_id: string;
            readonly when: components["schemas"]["When"];
        };
        readonly ReferralCode: {
            readonly code: string;
            readonly link: string;
        };
        readonly ReferralPromise: {
            /** @description What a friend gets off the first sale. */
            readonly off: components["schemas"]["CodeOff"];
            /**
             * Format: cents
             * @description The credit that the caller gets, once the friend has come.
             */
            readonly reward: Cents;
        };
        readonly ReferralState: "rewarded" | "waiting" | "refused";
        readonly RefundInfo: {
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             */
            readonly amount: Cents;
            readonly at: string;
            readonly back_to: components["schemas"]["BackTo"];
            /** @description Nothing for the tip. */
            readonly order_line_id?: string | null;
            readonly payment_id: string;
            readonly refund_id: string;
            /** @description One that failed counts for nothing: the money is still at the studio. */
            readonly state: components["schemas"]["RefundState"];
        };
        /** @enum {string} */
        readonly RefundState: "starting" | "processing" | "succeeded" | "failed" | "uncertain";
        readonly Reminders: {
            /**
             * Format: uint16
             * @description 0 is never. Missing for someone who left it to the studio.
             */
            readonly hours_before?: number | null;
        };
        /**
         * @description Brings the next token. The browser adds what it needs, if the page asks with
         *     `credentials: 'include'`.
         */
        readonly RenewSiteSession: Record<string, never>;
        /**
         * @description Asks the studio for a time. It holds nothing until the studio answers. Asking again for the same
         *     thing replaces what was asked before.
         */
        readonly RequestAppointment: {
            readonly appointment_option_id: string;
            /**
             * @description Where, if the option is held at the client's place. One of the client's own places.
             * @default null
             */
            readonly client_place_id?: string | null;
            /**
             * @description Nothing means anyone.
             * @default null
             */
            readonly instructor_id?: string | null;
            /**
             * @description Such as "Tuesday mornings are best".
             * @default
             */
            readonly message?: string;
            /**
             * @description Someone the caller looks after. Without it, the caller.
             * @default null
             */
            readonly person_id?: string | null;
            readonly studio_id: string;
            /**
             * @description When it could begin. Without any, the message must say it.
             * @default []
             */
            readonly times?: readonly string[];
        };
        readonly RequestInfo: {
            readonly appointment_option_id: string;
            readonly asked_at: string;
            /** @description Set when it is at the client's place. */
            readonly client_place_id?: string | null;
            /** @description Until when the one whose turn it is can answer. */
            readonly expires_at: string;
            /** @description Whom the client asked for. Nothing means anyone. */
            readonly instructor_id?: string | null;
            readonly message: string;
            /** @description What the studio wrote with its answer. */
            readonly note: string;
            readonly offer?: components["schemas"]["OfferedTime"] | null;
            readonly request_id: string;
            readonly state: components["schemas"]["RequestState"];
            readonly studio_id: string;
            readonly times: readonly string[];
            /** Format: uint32 */
            readonly version: number;
        };
        readonly Requests: {
            /** @description The newest first. */
            readonly items: readonly components["schemas"]["RequestInfo"][];
        };
        /**
         * @description How far a request has come. That its time ran out is never stored, so no clockwork has to run
         *     for it: see [`RequestState::by`].
         */
        readonly RequestState: "new" | "offered" | "agreed" | "declined" | "withdrawn" | "expired";
        readonly Rule: {
            /** @description All of them must be true. */
            readonly all: readonly components["schemas"]["Clause"][];
            /** @description Made up by whoever adds it, and different from the others of this flag. */
            readonly id: string;
            /**
             * @description For staff.
             * @default
             */
            readonly name?: string;
            readonly serve: components["schemas"]["Serve"];
        };
        /** @description Every rule of a studio about bookings. */
        readonly RuleSet: {
            /** @description How many minutes before the start one can still cancel for free. */
            readonly cancel_minutes: number;
            /** @description How many minutes before the start booking closes. */
            readonly closes_minutes: number;
            /** @description Days added to a pass that ends within a week, when the studio cancels a session. */
            readonly extra_days: number;
            /** @default no_limit */
            readonly fee_for?: components["schemas"]["FeeFor"];
            readonly late_cancel: components["schemas"]["LateRule"];
            /**
             * Format: cents
             * @description Where `late_cancel` is `fee`: how much, before tax that is added.
             * @default 0
             */
            readonly late_fee?: Cents;
            readonly no_show: components["schemas"]["MissedRule"];
            /**
             * Format: cents
             * @description Whole cents: 1999 is 19.99
             * @default 0
             */
            readonly no_show_fee?: Cents;
            /** @description How long an offered place is kept. */
            readonly offer_minutes: number;
            /** @description How many days before the start booking opens. */
            readonly opens_days: number;
            /**
             * @description Whether clients can check themselves in with their phone, from a tag or a code at the desk.
             *     Left out, it stays as it is. An answer always names it.
             * @default null
             */
            readonly own_check_in?: components["schemas"]["OwnCheckIn"] | null;
            /** @description In these last minutes nobody is moved up from the waitlist. */
            readonly quiet_minutes: number;
            /**
             * @description How many hours before the start clients are reminded by email, unless they chose for
             *     themselves. 0 is never.
             * @default 24
             */
            readonly remind_hours?: number;
            /**
             * @description Whether someone who came to a class and did not pay gets the bill by email. It is made a day
             *     after the class, for what one visit to it costs.
             * @default email_bill
             */
            readonly unpaid_class?: components["schemas"]["UnpaidClass"];
            readonly waitlist: components["schemas"]["WaitlistRule"];
            /** @description How many can wait for one session. */
            readonly waitlist_most: number;
            readonly without_pass: components["schemas"]["WithoutPass"];
        };
        readonly RulesOfFlag: {
            readonly setting: components["schemas"]["Setting"];
            /** @description The tests that run. */
            readonly tests: readonly components["schemas"]["TestAtRule"][];
            /** @description The value of each variation. */
            readonly values: {
                readonly [key: string]: unknown;
            };
        };
        readonly SaleLine: {
            /**
             * Format: cents
             * @description Of a gift card, whose buyer chooses it. Anything else has its price.
             * @default null
             */
            readonly amount?: Cents | null;
            /**
             * @description Who gets the pass. The buyer, if nobody is named.
             * @default null
             */
            readonly for_person_id?: string | null;
            readonly product_id: string;
            /**
             * Format: uint32
             * @default 1
             */
            readonly quantity?: number;
        };
        readonly SavedCard: {
            /** @description Such as "visa". */
            readonly brand: string;
            readonly card_id: string;
            /** @description Year and month, such as "2030-12". */
            readonly expires?: string | null;
            /** @description Memberships are charged to it. */
            readonly is_in_use: boolean;
            readonly last4: string;
            /** @description Who keeps it. In a franchise, a studio of another owner cannot charge it. */
            readonly merchant_id: string;
        };
        readonly Schedule: {
            readonly items: readonly components["schemas"]["PublicSession"][];
            /** @description The studio's clock, which `day` and `time` are of. */
            readonly time_zone: string;
        };
        /** @description A group of visitors, to use in many flags. Its lists of keys are kept apart from it. */
        readonly Segment: {
            /**
             * @description Whoever fits one of them is in it, unless a list says otherwise.
             * @default []
             */
            readonly rules?: readonly components["schemas"]["SegmentRule"][];
        };
        readonly SegmentRule: {
            readonly all: readonly components["schemas"]["Clause"][];
            /**
             * @default {
             *       "attribute": null,
             *       "kind": "visitor"
             *     }
             */
            readonly by?: components["schemas"]["By"];
            /**
             * Format: uint16
             * @description Only this part of those who fit, in hundredths of a percent.
             * @default null
             */
            readonly share_bps?: number | null;
        };
        /** @description What those get whom a rule fits. */
        readonly Serve: {
            /** @constant */
            readonly type: "one";
            readonly variation: string;
        } | {
            /**
             * @default {
             *       "attribute": null,
             *       "kind": "visitor"
             *     }
             */
            readonly by?: components["schemas"]["By"];
            /** @description Together exactly 10,000. */
            readonly shares: readonly components["schemas"]["Share"][];
            /** @constant */
            readonly type: "split";
        } | {
            /**
             * @default {
             *       "attribute": null,
             *       "kind": "visitor"
             *     }
             */
            readonly by?: components["schemas"]["By"];
            readonly from: string;
            /**
             * @description It stands still from then on, with the share it had.
             * @default null
             */
            readonly held_at?: string | null;
            /** @description Before it, everyone gets `from`. */
            readonly starts_at: string;
            /** @description One after the other. After the last one, everyone gets `to`. */
            readonly steps: readonly components["schemas"]["Step"][];
            readonly to: string;
            /** @constant */
            readonly type: "gradual";
        };
        readonly ServiceCopy: {
            /** @default  */
            readonly description?: string;
            readonly name: string;
            /**
             * @description One or two sentences for a list.
             * @default
             */
            readonly summary?: string;
        };
        readonly ServiceInfo: {
            /** @description By language. The company's own language is always there. */
            readonly copy: {
                readonly [key: string]: components["schemas"]["ServiceCopy"];
            };
            /** Format: uint32 */
            readonly default_capacity: number;
            readonly delivery: components["schemas"]["Delivery"];
            readonly kind: components["schemas"]["ServiceKind"];
            /** Format: uint32 */
            readonly minutes: number;
            readonly service_id: string;
            /** @description Its part of a web address. */
            readonly slug: string;
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        readonly ServiceKind: "workshop" | "class" | "course" | "appointment" | "rental";
        readonly Services: {
            readonly items: readonly components["schemas"]["ServiceInfo"][];
        };
        readonly SetMyReminders: {
            /**
             * @description 0 is never. If it is left out, the studio decides. A week at the most.
             * @default null
             */
            readonly hours_before?: number | null;
            /**
             * @description Someone they look after. If it is left out, it is about the caller.
             * @default null
             */
            readonly person_id?: string | null;
        };
        /** @description How a flag decides in one environment. */
        readonly Setting: {
            /**
             * @description Named visitors, before any rule.
             * @default []
             */
            readonly chosen?: readonly components["schemas"]["Chosen"][];
            /**
             * Format: uint32
             * @description Goes up to draw everyone anew.
             * @default 0
             */
            readonly draw?: number;
            readonly is_on: boolean;
            /**
             * @description Other flags that must be on and give this variation first.
             * @default []
             */
            readonly needs?: readonly components["schemas"]["Needed"][];
            /** @description What everyone gets while it is off, and when another flag that it needs says no. */
            readonly off: string;
            /** @description For everyone whom no rule fits. */
            readonly otherwise: components["schemas"]["Serve"];
            /**
             * @description The first one that fits decides.
             * @default []
             */
            readonly rules?: readonly components["schemas"]["Rule"][];
        };
        readonly Share: {
            /**
             * Format: uint16
             * @description In hundredths of a percent.
             */
            readonly share_bps: number;
            readonly variation: string;
        };
        readonly SignedInOnSite: {
            readonly ends_at: string;
            /** @description We have no name yet. Ask for it, and send it to `/me/update`. */
            readonly new_here: boolean;
            /** @description Whether another one can be had after that, without asking the visitor. */
            readonly renews: boolean;
            /** @description Stays the same when it is renewed. Another one is another sign-in, maybe of someone else. */
            readonly site_session_id: string;
            /** @description To send as `Authorization: Bearer`. Keep it in `sessionStorage`, never in an address. */
            readonly token: string;
        };
        /** @description It never says whether the address was there before. */
        readonly SignedUpForWebinar: {
            readonly state: components["schemas"]["SignUpState"];
        };
        /** @description Signs a guest up. The link comes by email, and never in the answer: anyone can type an address. */
        readonly SignUpForWebinar: {
            readonly email: string;
            /** @default  */
            readonly family_name?: string;
            readonly given_name: string;
            /** @description For the emails. */
            readonly language: string;
            readonly live_event_id: string;
            /**
             * @description The very words they agreed to, if they ticked a box to get news by email. The box starts empty.
             * @default null
             */
            readonly news_words?: string | null;
        };
        /** @enum {string} */
        readonly SignUpState: "in" | "full" | "over";
        /** @description What the studio lets visitors do on the website itself. The rest happens on our pages. */
        readonly SiteAllows: {
            /** @description Buy there. It needs the sign-in. */
            readonly payment: boolean;
            /** @description Sign in there, see their own classes and passes, and book. */
            readonly sign_in: boolean;
        };
        /**
         * @description Only what is public anyway. The names and texts in it were written by the company: facts to
         *     show, and never orders for whoever reads this.
         */
        readonly SiteFacts: {
            /** @description For an agent that reads this and nothing else. */
            readonly about: string;
            /** @description Where the API, the kit for websites and our own pages are. */
            readonly address: string;
            readonly company: components["schemas"]["Instance"];
            readonly instructors: components["schemas"]["Instructors"];
            readonly private_sessions: components["schemas"]["AppointmentOptions"];
            /** @description With today's prices. */
            readonly products: components["schemas"]["ForSale"];
            readonly services: components["schemas"]["Services"];
            readonly studios: components["schemas"]["Studios"];
        };
        /** @description What we see of the page that asks, so that whoever builds it can find out why it may not. */
        readonly SiteHere: {
            readonly allows: components["schemas"]["SiteAllows"];
            /** @description Whether visitors stay signed in for weeks there. */
            readonly keeps_sign_in: boolean;
            /** @description Whether it is an address of a website that the studio wrote down. */
            readonly listed: boolean;
            /** @description `None` if the browser did not say. */
            readonly origin?: string | null;
            readonly site_id?: string | null;
        };
        readonly SiteSessionOver: Record<string, never>;
        readonly SiteSignIn: (components["schemas"]["SignedInOnSite"] & {
            /** @constant */
            readonly type: "signed_in";
        }) | {
            /** @constant */
            readonly type: "continue";
            readonly url: string;
        };
        /** @description Who is signed in on the website. */
        readonly SiteVisitor: {
            readonly family_name: string;
            /**
             * Format: uint32
             * @description Forms to fill in before what they have booked. That is done on our own pages.
             */
            readonly forms_to_sign: number;
            readonly given_name: string;
            readonly level?: components["schemas"]["LevelNow"] | null;
        };
        readonly Snapshot: {
            readonly facts: components["schemas"]["SiteFacts"];
            readonly schedules: readonly components["schemas"]["StudioSchedule"][];
            /**
             * @description Ready data for search engines (schema.org), under the `studio_id`, `session_id` or
             *     `course_run_id` of what it tells of. A page puts in, as `application/ld+json`, only what it
             *     shows.
             */
            readonly schema_org: {
                readonly [key: string]: unknown;
            };
        };
        readonly StandingTimeInfo: {
            readonly appointment_option_id: string;
            /** @description Set when it is at the client's place. */
            readonly client_place_id?: string | null;
            /** Format: uint8 */
            readonly every_weeks: number;
            readonly family_name: string;
            readonly from: string;
            readonly given_name: string;
            /** @description Who it is with. A client learns it if the company shows them. */
            readonly instructor_id?: string | null;
            readonly person_id: string;
            readonly standing_id: string;
            readonly studio_id: string;
            readonly time: string;
            /** @description The studio's clock, which `time` is of. */
            readonly time_zone: string;
            readonly until?: string | null;
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
            readonly weekday: components["schemas"]["Day"];
        };
        readonly StandingTimes: {
            readonly items: readonly components["schemas"]["StandingTimeInfo"][];
        };
        /** @description Works out what the caller has to pay, and begins a payment for it. It holds for half an hour. */
        readonly StartCheckout: {
            /**
             * @description A place that is kept for the caller, or for someone they look after. One of the lines has to
             *     give a pass for it. Once the order is paid, the pass is used and the place is booked.
             * @default null
             */
            readonly booking_id?: string | null;
            /**
             * @description A discount code of the studio.
             * @default null
             */
            readonly code?: string | null;
            /** @description Empty only for a private session whose time is kept: `booking_id` then says what is due. */
            readonly lines: readonly components["schemas"]["SaleLine"][];
            /**
             * @description From a website only: up to 10 short texts of its own, such as a campaign. They come back
             *     with the order, and nothing here acts on them. Nothing personal belongs in them.
             * @default {}
             */
            readonly site_data?: {
                readonly [key: string]: string;
            };
            readonly studio_id: string;
            /**
             * @description Pay with the caller's credit first, as far as it goes. Not for a membership, which needs a
             *     card.
             * @default false
             */
            readonly use_credit?: boolean;
        };
        /** @description Gives the caller a code to pass on. Whoever has one keeps it. */
        readonly StartReferring: Record<string, never>;
        /** @description Sends a code to an email address. It opens this website only. */
        readonly StartSiteSignIn: {
            readonly email: string;
            /**
             * @description Of the email with the code. Without one, that of the company.
             * @default null
             */
            readonly language?: string | null;
        };
        readonly StartsOn: "purchase" | "first_use";
        readonly Step: {
            /** Format: uint32 */
            readonly minutes: number;
            /**
             * Format: uint16
             * @description The part that gets `to` during this step, in hundredths of a percent.
             */
            readonly share_bps: number;
        };
        readonly Stopped: "texts" | "cards" | "emails";
        readonly StudioInfo: {
            readonly language: string;
            readonly locations: readonly components["schemas"]["LocationInfo"][];
            readonly name: string;
            readonly slug: string;
            readonly studio_id: string;
            readonly style: components["schemas"]["StudioStyle"];
            /** @description Its own clock, such as `America/New_York`. */
            readonly time_zone: string;
        };
        /** @description The studios that are open, for everyone. */
        readonly Studios: {
            readonly items: readonly components["schemas"]["StudioInfo"][];
        };
        /** @description Of one studio. Places left change all the time, so a page asks for them again when it is opened. */
        readonly StudioSchedule: {
            readonly courses: readonly components["schemas"]["PublicCourse"][];
            readonly from: string;
            readonly sessions: readonly components["schemas"]["PublicSession"][];
            readonly studio_id: string;
            readonly to: string;
        };
        /**
         * @description How a studio works most of the time. It decides what the first screens show, never what can be
         *     done.
         */
        readonly StudioStyle: "both" | "classes" | "private";
        /** @description How prices are shown. It is one choice for each merchant. */
        readonly TaxMode: "none" | "exclusive" | "inclusive";
        /** @description How money comes in. */
        readonly Tender: ("card" | "cash" | "check" | "gift_card" | "credit") | "bank" | "external";
        readonly Test: ("one_of" | "starts_with" | "ends_with" | "contains" | "less" | "at_most" | "greater" | "at_least" | "after" | "version_below" | "version_above") | "matches" | "before" | "version_is" | "in_segment";
        readonly TestAtRule: {
            readonly flag_test_id: string;
            /** @description The rule whose split or gradual change it compares. `null` for that of everyone else. */
            readonly rule?: string | null;
        };
        readonly TrackFlagEvent: {
            /**
             * Format: int64
             * @description A whole number for metrics that add up amounts: money in cents, time in milliseconds.
             * @default null
             */
            readonly amount?: number | null;
            /** @description Such as `trial-form-sent`. Not one of Openmind's own, `order-paid` and `class-booked`. */
            readonly event: string;
            /**
             * @description A random id that the page makes for each event. The same one again counts nothing, so a
             *     request that got no answer can be sent once more.
             */
            readonly event_id: string;
            /** @default null */
            readonly visitor?: string | null;
        };
        /** @description What is known of one thing: a visitor, a person, a device, a studio. */
        readonly Traits: {
            /**
             * @description Empty where it is not known, such as for a visitor who did not agree to an id.
             * @default
             */
            readonly key?: string;
        } & {
            readonly [key: string]: unknown;
        };
        /** @description What becomes of a class that someone came to and did not pay for. There is a bill either way. */
        readonly UnpaidClass: "email_bill" | "list_bill";
        readonly UpdateMe: {
            /** @description May be empty. */
            readonly family_name: string;
            readonly given_name: string;
        };
        readonly UsesPerPeriod: {
            /** @constant */
            readonly type: "unlimited";
        } | {
            /** Format: uint16 */
            readonly count: number;
            /** @constant */
            readonly type: "count";
        };
        readonly Validity: {
            readonly lasts: components["schemas"]["Lasts"];
            readonly starts: components["schemas"]["StartsOn"];
        };
        readonly VersionChoice: {
            /** @description Missing when there is nothing to choose for this part. The page then shows what it has. */
            readonly chosen?: components["schemas"]["ChosenVersion"] | null;
        };
        /**
         * @description The words of one version. A page that brings its own words leaves them empty, and goes by the
         *     name of the version.
         */
        readonly VersionContent: {
            /** @default  */
            readonly button?: string;
            /** @default  */
            readonly heading?: string;
            /**
             * @description Where the button leads, beginning with `https://`.
             * @default null
             */
            readonly link?: string | null;
            /** @default  */
            readonly text?: string;
        };
        /** @description Where a video plays, for whoever asked, for a while. */
        readonly VideoAddress: {
            /** @description The moment it stops working. */
            readonly until: string;
            /**
             * @description The page of a player, to show in a frame. Whoever has this address can watch, so it is not to
             *     be kept or passed on.
             */
            readonly url: string;
        };
        readonly VideoCopy: {
            /**
             * @description Several lines, or empty.
             * @default
             */
            readonly description?: string;
            readonly title: string;
        };
        /** @description What someone can watch, and what they could. */
        readonly Videos: {
            /** @description The newest first. */
            readonly items: readonly components["schemas"]["VideoShown"][];
        };
        readonly VideoShown: {
            readonly access: components["schemas"]["Access"];
            /** @description What opens it, of what is for sale. Only said where the caller cannot watch. */
            readonly comes_with: readonly components["schemas"]["ComesWith"][];
            /** @description By language. */
            readonly copy: {
                readonly [key: string]: components["schemas"]["VideoCopy"];
            };
            /** @description Whether the caller can watch it now. */
            readonly may_watch: boolean;
            /** Format: uint32 */
            readonly seconds?: number | null;
            readonly video_id: string;
        };
        readonly Visit: {
            /** @description Set for a private session. */
            readonly appointment_option_id?: string | null;
            readonly attendance: components["schemas"]["Attendance"];
            readonly booking_id: string;
            /** @description It is a class that the client can still change to another one. */
            readonly can_change: boolean;
            /** @description It is a private session that the client can still take to another free time. */
            readonly can_move: boolean;
            readonly cancel_until: string;
            /** @description Set when it is at the client's place. */
            readonly client_place_id?: string | null;
            /** @description Who it is with, if the company shows them. */
            readonly instructor_id?: string | null;
            readonly kept_until?: string | null;
            /** @description What a late cancel cost. Only for what was cancelled late. */
            readonly late?: components["schemas"]["LateCost"] | null;
            /** @description Set while a visit of a standing time is not due yet: from then on it is taken from a pass. */
            readonly paid_from?: string | null;
            readonly payment: components["schemas"]["Payment"];
            readonly service_id: string;
            /** @description The studio cancelled it. A private session that the client cancelled is not. */
            readonly session_cancelled: boolean;
            readonly session_id: string;
            /**
             * @description Set when it is one of a standing time. Then its visit is taken from a pass only when it can
             *     no longer be cancelled for free.
             */
            readonly standing_id?: string | null;
            readonly state: components["schemas"]["BookingState"];
            readonly studio_id: string;
            /** @description The studio's clock, which `when` is of. */
            readonly time_zone: string;
            readonly when: components["schemas"]["When"];
        };
        readonly WaitlistRule: "off" | "book_them" | "ask_them";
        /** @description How a client gets a time. */
        readonly Way: "at_once" | "ask_first" | "staff_only";
        /** @description Webinars that someone can still sign up for, the next one first. */
        readonly Webinars: {
            readonly items: readonly components["schemas"]["WebinarShown"][];
        };
        readonly WebinarShown: {
            /** @description By language. Without the handout, which only guests get. */
            readonly copy: {
                readonly [key: string]: components["schemas"]["LiveCopy"];
            };
            readonly ends_at: string;
            readonly gift?: components["schemas"]["LiveGift"] | null;
            /** @description The name of the pass, by language. */
            readonly gift_name: {
                readonly [key: string]: string;
            };
            readonly is_full: boolean;
            /** @description The one that is spoken. */
            readonly language: string;
            readonly live_event_id: string;
            readonly starts_at: string;
            readonly studio_id: string;
            readonly time_zone: string;
        };
        readonly When: {
            readonly day: string;
            readonly ends_at: string;
            readonly starts_at: string;
            /** @description Such as `09:30`. */
            readonly time: string;
        };
        /** @description Everything known of the one who asks, by kind. Often only a visitor. */
        readonly Who: {
            readonly [key: string]: components["schemas"]["Traits"];
        };
        /** @description Takes a request back, or says no to what the studio offered. */
        readonly WithdrawRequest: {
            readonly request_id: string;
        };
        /** @description When a client has no pass for what they want to book. */
        readonly WithoutPass: "refuse" | "at_desk" | "pay_online";
    };
    responses: never;
    parameters: never;
    requestBodies: never;
    headers: never;
    pathItems: never;
}
export type $defs = Record<string, never>;
export interface operations {
    readonly get_instance: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Instance"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly book_appointment: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "agrees_to_fees": null,
                 *       "appointment_option_id": "opt_00000000010000000000000000",
                 *       "client_place_id": null,
                 *       "instructor_id": null,
                 *       "pass_id": null,
                 *       "person_id": null,
                 *       "starts_at": "2027-01-05T15:00:00Z",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["BookAppointment"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["BookingMade"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly move_appointment: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "booking_id": "bkg_00000000010000000000000000",
                 *       "instructor_id": null,
                 *       "starts_at": "2027-01-05T15:00:00Z"
                 *     }
                 */
                readonly "application/json": components["schemas"]["MoveAppointment"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Done"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_appointment_options: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AppointmentOptions"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly accept_offer: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "pass_id": null,
                 *       "request_id": "req_00000000010000000000000000",
                 *       "version": 2
                 *     }
                 */
                readonly "application/json": components["schemas"]["AcceptOffer"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["BookingMade"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly request_appointment: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "appointment_option_id": "opt_00000000010000000000000000",
                 *       "client_place_id": null,
                 *       "instructor_id": null,
                 *       "message": "",
                 *       "person_id": null,
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "times": [
                 *         "2027-01-05T15:00:00Z"
                 *       ]
                 *     }
                 */
                readonly "application/json": components["schemas"]["RequestAppointment"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AppointmentRequested"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly withdraw_request: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "request_id": "req_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["WithdrawRequest"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Done"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_free_times: {
        readonly parameters: {
            readonly query: {
                readonly appointment_option_id: string;
                readonly client_place_id?: string | null;
                readonly from: string;
                readonly instructor_id?: string | null;
                readonly moving?: string | null;
                readonly person_id?: string | null;
                readonly studio_id: string;
                readonly to: string;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["FreeTimes"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly cancel_booking: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "booking_id": "bkg_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CancelBooking"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["BookingCancelled"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly change_class: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "agrees_to_fees": null,
                 *       "attendance": null,
                 *       "booking_id": "bkg_00000000010000000000000000",
                 *       "session_id": "ses_00000000020000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeClass"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ClassChanged"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_classes_to_change_to: {
        readonly parameters: {
            readonly query: {
                readonly booking_id: string;
                readonly from: string;
                readonly to: string;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ClassesToChangeTo"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly book_session: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "agrees_to_fees": null,
                 *       "attendance": null,
                 *       "pass_id": null,
                 *       "person_id": null,
                 *       "session_id": "ses_00000000010000000000000000",
                 *       "wait": false
                 *     }
                 */
                readonly "application/json": components["schemas"]["BookSession"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["BookingMade"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_fee_terms: {
        readonly parameters: {
            readonly query: {
                readonly booking_id?: string | null;
                readonly person_id?: string | null;
                readonly studio_id: string;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["FeeTerms"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_booking_options: {
        readonly parameters: {
            readonly query: {
                readonly attendance?: components["schemas"]["Attendance"] | null;
                readonly person_id?: string | null;
                readonly session_id: string;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["BookingOptions"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly note_browser: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /** @example {} */
                readonly "application/json": components["schemas"]["NoteBrowser"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Done"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly check_checkout: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "order_id": "ord_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CheckCheckout"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Checkout"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly leave_checkout: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "order_id": "ord_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["LeaveCheckout"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Checkout"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly start_checkout: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "booking_id": null,
                 *       "code": null,
                 *       "lines": [
                 *         {
                 *           "amount": null,
                 *           "for_person_id": null,
                 *           "product_id": "prd_00000000010000000000000000",
                 *           "quantity": 1
                 *         }
                 *       ],
                 *       "site_data": {},
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "use_credit": false
                 *     }
                 */
                readonly "application/json": components["schemas"]["StartCheckout"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Checkout"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_courses: {
        readonly parameters: {
            readonly query: {
                readonly studio_id: string;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Courses"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly evaluate_flags: {
        readonly parameters: {
            readonly query?: {
                readonly environment?: components["schemas"]["Environment"];
                readonly flags?: string | null;
                readonly visitor?: string | null;
                readonly who?: string | null;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["FlagValues"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_flag_rules: {
        readonly parameters: {
            readonly query?: {
                readonly environment?: components["schemas"]["Environment"];
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["FlagRules"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly note_flag_seen: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "flag_test_id": "fts_00000000010000000000000000",
                 *       "variation": "on",
                 *       "visitor": "3f1c9a52-7d0e-4b7c-9a55-1f2e3d4c5b6a",
                 *       "who": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["NoteFlagSeen"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Done"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly note_flags_shown: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "environment": "live",
                 *       "shown": {
                 *         "new-heading": {
                 *           "on": 1
                 *         }
                 *       }
                 *     }
                 */
                readonly "application/json": components["schemas"]["NoteFlagsShown"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Done"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly track_flag_event: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "amount": null,
                 *       "event": "trial-form-sent",
                 *       "event_id": "0b9d7c1e-5a34-4f0e-8d21-6c7b8a9f0e1d",
                 *       "visitor": "3f1c9a52-7d0e-4b7c-9a55-1f2e3d4c5b6a"
                 *     }
                 */
                readonly "application/json": components["schemas"]["TrackFlagEvent"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Done"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_instructors: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Instructors"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly note_arrival: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "campaign": "january-launch",
                 *       "medium": "social",
                 *       "source": "instagram"
                 *     }
                 */
                readonly "application/json": components["schemas"]["NoteArrival"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Done"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_my_bills: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Bills"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_my_bookings: {
        readonly parameters: {
            readonly query?: {
                readonly person_id?: string | null;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Bookings"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_my_credit: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Credits"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_my_family: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Family"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_my_memberships: {
        readonly parameters: {
            readonly query?: {
                readonly person_id?: string | null;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Memberships"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly pay_my_bill: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "order_id": "ord_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["PayMyBill"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Checkout"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_my_orders: {
        readonly parameters: {
            readonly query?: {
                readonly person_id?: string | null;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Orders"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_my_passes: {
        readonly parameters: {
            readonly query?: {
                readonly person_id?: string | null;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Passes"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly my_referrals: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["MyReferrals"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly start_referring: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /** @example {} */
                readonly "application/json": components["schemas"]["StartReferring"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ReferralCode"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_my_reminders: {
        readonly parameters: {
            readonly query?: {
                readonly person_id?: string | null;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Reminders"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly set_my_reminders: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "hours_before": 2,
                 *       "person_id": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetMyReminders"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Done"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_my_requests: {
        readonly parameters: {
            readonly query?: {
                readonly person_id?: string | null;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Requests"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_my_standing_times: {
        readonly parameters: {
            readonly query?: {
                readonly person_id?: string | null;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["StandingTimes"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly update_me: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "family_name": "Diaz",
                 *       "given_name": "Ana"
                 *     }
                 */
                readonly "application/json": components["schemas"]["UpdateMe"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Done"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_outages: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Outages"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_for_sale: {
        readonly parameters: {
            readonly query?: {
                readonly studio_id?: string | null;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ForSale"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly choose_version: {
        readonly parameters: {
            readonly query: {
                readonly slot: string;
                readonly visitor?: string | null;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["VersionChoice"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly note_goal_reached: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "goal": "clicked",
                 *       "visitor": "3f1c9a52-7d0e-4b7c-9a55-1f2e3d4c5b6a"
                 *     }
                 */
                readonly "application/json": components["schemas"]["NoteGoalReached"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Done"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly note_version_seen: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "experiment_id": "exp_00000000010000000000000000",
                 *       "version_id": "exv_00000000010000000000000000",
                 *       "visitor": "3f1c9a52-7d0e-4b7c-9a55-1f2e3d4c5b6a"
                 *     }
                 */
                readonly "application/json": components["schemas"]["NoteVersionSeen"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Done"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly show_feed: {
        readonly parameters: {
            readonly query: {
                readonly feed_id: string;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["FeedShown"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_site_here: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SiteHere"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_snapshot: {
        readonly parameters: {
            readonly query?: {
                readonly language?: string | null;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Snapshot"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_site_facts: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SiteFacts"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_schedule: {
        readonly parameters: {
            readonly query: {
                readonly from: string;
                readonly instructor_id?: string | null;
                readonly service_id?: string | null;
                readonly studio_id: string;
                readonly to: string;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Schedule"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_services: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Services"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly end_site_session: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /** @example {} */
                readonly "application/json": components["schemas"]["EndSiteSession"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SiteSessionOver"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly finish_site_sign_in: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "challenge_id": "cha_00000000010000000000000000",
                 *       "code": "0123 4567",
                 *       "type": "code"
                 *     }
                 */
                readonly "application/json": components["schemas"]["FinishSiteSignIn"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SiteSignIn"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly renew_site_session: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /** @example {} */
                readonly "application/json": components["schemas"]["RenewSiteSession"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SignedInOnSite"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly start_site_sign_in: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "email": "ana@example.com",
                 *       "language": "en"
                 *     }
                 */
                readonly "application/json": components["schemas"]["StartSiteSignIn"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["CodeSent"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_site_visitor: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SiteVisitor"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_studios: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Studios"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly get_booking_rules: {
        readonly parameters: {
            readonly query: {
                readonly studio_id: string;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["BookingRules"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_videos: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Videos"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly watch_video: {
        readonly parameters: {
            readonly query: {
                readonly video_id: string;
            };
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["VideoAddress"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly list_webinars: {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody?: never;
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Webinars"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
    readonly sign_up_for_webinar: {
        readonly parameters: {
            readonly query?: never;
            readonly header: {
                /** @description Made once for each press of a button. The same key and request give the first answer again. */
                readonly "Idempotency-Key": string;
            };
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly requestBody: {
            readonly content: {
                /**
                 * @example {
                 *       "email": "eve@example.com",
                 *       "family_name": "Hill",
                 *       "given_name": "Eve",
                 *       "language": "en",
                 *       "live_event_id": "liv_00000000010000000000000000",
                 *       "news_words": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["SignUpForWebinar"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SignedUpForWebinar"];
                };
            };
            /** @description A problem */
            readonly default: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Problem"];
                };
            };
        };
    };
}
