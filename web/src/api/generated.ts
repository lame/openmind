// Made by `npm run gen`. Do not edit.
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
    readonly "/api/v1/agents/allow": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Let a program act for me
         * @description Gives a program some of what it asked for, until a day. It never gets more than the person may do themselves.
         */
        readonly post: operations["allow_agent"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/agents/asked": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What a program asks for
         * @description Reads the address that a program sent the person here with, for the page that asks them.
         */
        readonly get: operations["get_access_asked"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/agents/grants": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Programs that may act for someone
         * @description Which programs act for the caller or, for who runs the company, for anyone.
         */
        readonly get: operations["list_grants"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/agents/grants/end": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Stop a program
         * @description The program can do nothing more from now on.
         */
        readonly post: operations["end_grant"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/agents/grants/stop-all": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Stop all programs
         * @description Ends every grant and every API key: one's own, or those of everyone.
         */
        readonly post: operations["stop_agents"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/agents/keys/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Make an API key
         * @description For a server that acts without anyone at a browser. It acts for the person who made it, and is shown once.
         */
        readonly post: operations["create_api_key"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/agents/programs": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Programs written down here
         * @description Those that do not describe themselves at an address of their own.
         */
        readonly get: operations["list_programs"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/agents/programs/add": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Write a program down
         * @description Lets a program that does not describe itself ask people for access. Each person still decides.
         */
        readonly post: operations["add_program"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/agents/programs/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a program
         * @description It can ask nobody any more, and all that people let it do ends.
         */
        readonly post: operations["remove_program"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/address": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Where a private session is
         * @description The address of a private session at the client's place, for its instructor and the desk, until a day after its end.
         */
        readonly get: operations["get_visit_address"];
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
    readonly "/api/v1/appointments/book-for-client": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Book a private session for a client
         * @description Books any time at which the instructor and a room are free, also outside the usual hours and without notice. It takes the visit from a pass of the client. Without one they pay at the session. Instructors can do it for their own sessions.
         */
        readonly post: operations["book_appointment_for_client"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/hours": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * When someone can be booked
         * @description The hours in which one person gives private sessions in a studio, with single days that differ, and how they want to be booked.
         */
        readonly get: operations["get_bookable_hours"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/hours/set": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Set when someone can be booked
         * @description Replaces the hours in which one person gives private sessions in a studio. A single day can add hours or take some out, such as for a holiday. What is booked already stays.
         */
        readonly post: operations["set_bookable_hours"];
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
    readonly "/api/v1/appointments/move-for-client": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Move the private session of a client
         * @description Moves a private session to any time at which the instructor and a room are free. The visit that paid for it stays with it. Instructors can move their own.
         */
        readonly post: operations["move_appointment_for_client"];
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
    readonly "/api/v1/appointments/options/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Stop offering a private session
         * @description Nobody can book it any more. What is booked already takes place.
         */
        readonly post: operations["archive_appointment_option"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/options/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a private session
         * @description Replaces one way to have a private service. What is booked already keeps its time and what was paid.
         */
        readonly post: operations["change_appointment_option"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/options/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a private session
         * @description Adds one way to have a private service, such as 60 minutes alone at the studio: how it is booked and paid, in which rooms and with whom. Its people need bookable hours before anyone can take a time.
         */
        readonly post: operations["create_appointment_option"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/options/office": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Private sessions for staff
         * @description Every way to have a private session, also those that only staff book, with its rooms, its people and the time around it.
         */
        readonly get: operations["list_office_options"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/requests": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Requests to answer
         * @description What clients of a studio asked for in the last 30 days and is not settled. Instructors see what is for them, or for anyone who gives that session.
         */
        readonly get: operations["list_open_requests"];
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
    readonly "/api/v1/appointments/requests/answer": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Answer a request
         * @description Offers a client the time for a private session, or says that there is none. Only the desk can say no to a request that is for anyone. The time is kept for a day, and the client's yes books it. A new answer replaces the last one. Instructors can offer their own times.
         */
        readonly post: operations["answer_request"];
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
    readonly "/api/v1/appointments/rules/set": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Set how someone is booked
         * @description Replaces how one person wants to be booked for private sessions: how long before, how far ahead, how many a day, the time in between, and what happens with new clients.
         */
        readonly post: operations["set_time_rules"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/standing": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Standing times
         * @description The private sessions that clients of a studio have every week, or every few weeks. Instructors see their own.
         */
        readonly get: operations["list_standing_times"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/standing/end": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * End a standing time
         * @description Ends a standing time after a last day. What is booked after it is cancelled at no cost to the client. Instructors can end their own.
         */
        readonly post: operations["end_standing_time"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/appointments/standing/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Give a client a standing time
         * @description Books a client the same private session every week, or every few weeks, four weeks ahead at a time. The first day must be free. The answer names the days on which it cannot be. A visit is taken from a pass when a session can no longer be cancelled for free. Instructors can do it for their own sessions.
         */
        readonly post: operations["start_standing_time"];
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
    readonly "/api/v1/auth/authenticator/confirm": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Confirm my authenticator app
         * @description Turns the authenticator app on as a second factor. With the first second factor come the recovery codes, and every other browser and phone is signed out.
         */
        readonly post: operations["confirm_authenticator"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/authenticator/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove my authenticator app
         * @description Turns the authenticator app off. It needs the second factor of the last 10 minutes.
         */
        readonly post: operations["remove_authenticator"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/authenticator/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add an authenticator app
         * @description Makes the secret for an authenticator app, for someone who signed in within the last 10 minutes. It counts only after a code from the app was sent.
         */
        readonly post: operations["start_authenticator"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/email/finish": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Sign in with a code
         * @description Signs in the person whose email address the code was sent to. Someone new becomes a client. Someone with a second factor has to show it next.
         */
        readonly post: operations["finish_email_sign_in"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/email/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Ask for a sign-in code
         * @description Sends a code to an email address. The answer does not tell whether anyone has that address.
         */
        readonly post: operations["start_email_sign_in"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/outside/finish": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Sign in with another service
         * @description Signs in the person the other service names. Someone new becomes a client. Someone with a second factor has to show it next.
         */
        readonly post: operations["finish_outside_sign_in"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/outside/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Begin a sign-in with another service
         * @description Gives the address at the other service to send the person to. They come back to the page /sign-in/return with a code.
         */
        readonly post: operations["start_outside_sign_in"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/passkey/finish": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Sign in with a passkey
         * @description Signs in the person whose passkey was shown. It counts as two factors, so nothing more is asked.
         */
        readonly post: operations["finish_passkey_sign_in"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/passkey/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Begin a sign-in with a passkey
         * @description Gives what the browser or phone needs to ask for any passkey of this studio.
         */
        readonly post: operations["start_passkey_sign_in"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/passkeys": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * My passkeys
         * @description The passkeys of the person who asks, and when each was last used.
         */
        readonly get: operations["list_passkeys"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/passkeys/finish": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a passkey
         * @description Keeps the passkey that the browser or phone just made. With the first second factor come the recovery codes, and every other browser and phone is signed out.
         */
        readonly post: operations["finish_passkey"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/passkeys/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a passkey
         * @description Ends the use of one passkey. It needs the second factor of the last 10 minutes.
         */
        readonly post: operations["remove_passkey"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/passkeys/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Begin to add a passkey
         * @description Gives what the browser or phone needs to make a passkey, for someone who signed in within the last 10 minutes.
         */
        readonly post: operations["start_passkey"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/password/set": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Set my password
         * @description Sets or replaces the password of the person who asks, who must have signed in within the last 10 minutes. Every other browser and phone is signed out, and every program that acts for this person is stopped.
         */
        readonly post: operations["set_password"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/password/sign-in": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Sign in with a password
         * @description Signs a person in. The answer does not tell whether the address or the password was wrong. Someone with a second factor has to show it next.
         */
        readonly post: operations["sign_in_with_password"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/recovery-codes/renew": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Make new recovery codes
         * @description Makes ten new recovery codes. The old ones no longer work.
         */
        readonly post: operations["renew_recovery_codes"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/second-step/finish": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Show the second factor
         * @description Ends a sign-in that asked for a second step, or makes a sign-in strong again for 10 minutes.
         */
        readonly post: operations["finish_second_step"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/second-step/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Show my second factor again
         * @description Begins the second step again for someone who is signed in, before something that needs a strong sign-in.
         */
        readonly post: operations["start_confirm"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/sessions": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Where I am signed in
         * @description The browsers and phones where the person who asks is signed in.
         */
        readonly get: operations["list_sessions"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/sessions/end": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Sign another device out
         * @description Ends one sign-in of the person who asks.
         */
        readonly post: operations["end_session"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/sessions/end-on-site": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Sign out on another website
         * @description Ends one sign-in of the person who asks on a website of the studio.
         */
        readonly post: operations["end_my_site_session"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/auth/sign-out": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Sign out
         * @description Ends the sign-in that the request came with.
         */
        readonly post: operations["sign_out"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/board": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The board of a studio
         * @description All that is still to do in a studio, with its lanes, projects and people, and what was finished in the last two weeks.
         */
        readonly get: operations["get_board"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/board/set-up": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Choose the lanes and kinds of task
         * @description Replaces the rows of the board and the kinds of task, for all studios. Send all that should stay, each with its id. One that is left out is put away: open tasks in that row go into none, and open tasks of that kind keep its minutes.
         */
        readonly post: operations["set_up_board"];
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
    readonly "/api/v1/card-accounts": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Accounts that take cards
         * @description Which account at Stripe takes the cards of each merchant, and whether it works. No key is ever shown.
         */
        readonly get: operations["list_card_accounts"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/card-accounts/connect": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Connect an account that takes cards
         * @description Keeps the keys of a merchant's own Stripe account, after they were tried there. The secret one is sealed and never shown again.
         */
        readonly post: operations["connect_card_account"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/card-accounts/disconnect": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Disconnect an account that takes cards
         * @description Forgets the keys of a merchant's Stripe account. Nobody can pay by card then. The account, its money and the address that its news go to stay as they are at Stripe. While a payment or a refund is under way, it is refused, unless `even_if_open` says that the key will never work again.
         */
        readonly post: operations["disconnect_card_account"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/change-sets": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Proposed changes
         * @description What was proposed: by the program itself, by the person who asks or, for who runs the company, by anyone. The newest hundred.
         */
        readonly get: operations["list_change_sets"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/change-sets/apply": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Make the proposed changes
         * @description Makes all the changes of a set, or none. Those that reach clients, or need a new sign-in, only a person can apply: give them the `address` of the set.
         */
        readonly post: operations["apply_changes"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/change-sets/one": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * One set of proposed changes
         * @description What each change would do now, or did when it was applied. Send its `preview_hash` to apply them.
         */
        readonly get: operations["get_change_set"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/change-sets/propose": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Propose changes
         * @description Checks up to 50 changes together and keeps them for someone to look at. It answers what they would do. Nothing happens until they are applied.
         */
        readonly post: operations["propose_changes"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/change-sets/refuse": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Drop the proposed changes
         * @description Closes a set of changes without making any of them.
         */
        readonly post: operations["refuse_changes"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/checkout/card-form": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The form to pay in
         * @description What a page needs to show the card form of Stripe for an order of the caller. It comes from Stripe each time and is stored nowhere. For a membership the form also keeps the card, as `start_checkout` says.
         */
        readonly get: operations["get_card_form"];
        readonly put?: never;
        readonly post?: never;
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
    readonly "/api/v1/client-levels": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The levels of clients
         * @description The levels a client can have, the lowest first.
         */
        readonly get: operations["list_client_levels"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/client-levels/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a level
         * @description Removes a level. Whoever has it no longer does.
         */
        readonly post: operations["archive_client_level"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/client-levels/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a level for clients
         * @description Adds a level above all the others.
         */
        readonly post: operations["create_client_level"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/client-levels/end": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Take a level away
         * @description Ends a level that was given by hand. It counts at once.
         */
        readonly post: operations["end_client_level"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/client-levels/give": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Give a client a level
         * @description Gives a client a level by hand, until a day or until someone ends it.
         */
        readonly post: operations["give_client_level"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/client-levels/order": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Put the levels in order
         * @description Says which level is above which. When a client has several, the highest counts.
         */
        readonly post: operations["order_client_levels"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/client-levels/rename": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Rename a level
         * @description Changes the name of a level. Whoever has it keeps it.
         */
        readonly post: operations["rename_client_level"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/company": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The company
         * @description The company's name, default language and look, with the version that its next change needs, and whether clients can book yet.
         */
        readonly get: operations["get_company"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/company/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change the company
         * @description Replaces the company's name, default language and look.
         */
        readonly post: operations["change_company"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/company/go-live": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Start to take bookings
         * @description From now on clients can book, and what they use of their passes is written in the books. It cannot be undone.
         */
        readonly post: operations["go_live"];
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
    readonly "/api/v1/courses/cancel": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Cancel a course
         * @description Cancels every session of a course that has yet to begin, and takes everyone out of it. What they paid for those sessions is not paid back by itself: `list_course_people` names the order of each, for a refund.
         */
        readonly post: operations["cancel_course_run"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/courses/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a course
         * @description Replaces how many can join, until when, and whether a single session can be booked. Its sessions are changed one by one, with `change_session`.
         */
        readonly post: operations["change_course_run"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/courses/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Plan a course
         * @description Plans a course or a workshop with all of its days. People join it as a whole, with a product of the kind `course` that names it.
         */
        readonly post: operations["create_course_run"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/courses/leave": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Take someone out of a course
         * @description Cancels the bookings of a client in every session of a course that has yet to begin, so that someone else can join. The visits go back to their pass. A refund is noted by itself, with `refund_order`.
         */
        readonly post: operations["leave_course"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/courses/office": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The courses for staff
         * @description The courses of a studio with their sessions, also drafts and those that are over, the newest first.
         */
        readonly get: operations["list_course_runs"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/courses/open": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Show a course
         * @description Shows a course that was a draft to everyone, with all of its sessions. From then on people can join.
         */
        readonly post: operations["open_course_run"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/courses/people": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Who joined a course
         * @description Everyone who joined a course, also those who left it, with the order they paid.
         */
        readonly get: operations["list_course_people"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/courses/sessions/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a session to a course
         * @description Plans one more session of a course, also after its last one, and books everyone who joined it, for nothing. It takes a visit they have left of the course, or gives them one more.
         */
        readonly post: operations["add_course_session"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/bill/let-go": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Let go of a bill
         * @description Nobody has to pay for this private session any more. It is no income. A bill of a membership is let go with `waive_period`.
         */
        readonly post: operations["let_bill_go"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/book": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Book for a client
         * @description Books a place for a client, also shortly after the start. It takes the visit from a pass of theirs. Without one they pay at the desk.
         */
        readonly post: operations["book_for_client"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/cancel": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Cancel for a client
         * @description Cancels the booking of a client by the studio's rules, or without any cost to them.
         */
        readonly post: operations["cancel_for_client"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/check-in": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Check in
         * @description Notes that someone came. Instructors can do it for their own sessions. It is possible from twelve hours before the start to a day after the end.
         */
        readonly post: operations["check_in"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/forgive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Let it pass
         * @description Lets a late cancel or a missed visit pass. The visit goes back to the pass it came from.
         */
        readonly post: operations["forgive_booking"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/gift-card/use": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Use a gift card for a client
         * @description Turns a gift card into credit of a client who brought it to the desk. It happens once, with the whole amount.
         */
        readonly post: operations["use_gift_card_for_client"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/no-show": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Mark as missing
         * @description Notes that someone did not come. The studio's rules say whether the visit is used up. A day after the end it happens by itself to whoever was not checked in.
         */
        readonly post: operations["mark_no_show"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/owed": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Open bills
         * @description The bills of a studio for memberships and private sessions that nobody has paid yet, the oldest first, 100 at most. Each can be paid at the desk.
         */
        readonly get: operations["list_owed"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/products": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What the desk can sell
         * @description What can be sold at the desk of a studio today, also fees and what clients cannot buy by themselves, with today's price for everyone and for someone new. Without either price, it is only for people with some tag, who pay the price of that.
         */
        readonly get: operations["list_at_desk"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/roster": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Who comes
         * @description Everyone who has a place in a session, waits for one, or cancelled late. Instructors see that of their own sessions.
         */
        readonly get: operations["get_roster"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/sale": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * One sale
         * @description What was sold, how it was paid and what went back.
         */
        readonly get: operations["get_order"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/sale/drop": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Give up a sale
         * @description Drops a sale that was started and not paid.
         */
        readonly post: operations["drop_sale"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/sale/pay": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Take the money for a sale
         * @description Notes how a sale was paid: in cash, by check, with the buyer's credit, or elsewhere, such as with the studio's card machine. The amounts must add up to the total. Then the client has what they bought.
         */
        readonly post: operations["pay_sale"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/sale/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Start a sale
         * @description Works out what someone pays for visits, packs, memberships, courses, things, fees and gift cards, with today's prices, a discount and tax. It holds for half an hour. Nothing is paid or given yet.
         */
        readonly post: operations["start_sale"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/sales": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The sales of a studio
         * @description What a studio sold, the newest first, 50 at a time. Give the lowest number of a page as `below` to see the next one.
         */
        readonly get: operations["list_sales"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/undo-check-in": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Undo a check-in
         * @description Takes a check-in back, up to a day after the end.
         */
        readonly post: operations["undo_check_in"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/desk/use-pass": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Pay with a pass
         * @description Takes the visit of a booking that is still to be paid from a pass of the client. If there is a bill for it, nobody has to pay that any more, and a deposit goes back.
         */
        readonly post: operations["use_pass"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/discounts": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Discount codes
         * @description The codes that make a sale cheaper, also those that are over, and how often each was used.
         */
        readonly get: operations["list_discounts"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/discounts/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a discount code
         * @description Changes what a code does or when it works. Sales that were started keep what they had. To end a code, set `until` to now, or to its `from` if it has not begun.
         */
        readonly post: operations["change_discount"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/discounts/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Make a discount code
         * @description Makes a code that takes a percentage or an amount off a sale, on the web and at the desk. It can have a first and a last moment, and a limit for all sales and for each client. A code that takes everything off gives passes away. Of a membership it makes only the first payment cheaper.
         */
        readonly post: operations["create_discount"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/forms/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a form
         * @description Asks nobody for this form any longer. What was signed stays.
         */
        readonly post: operations["archive_form"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/forms/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a form
         * @description Replaces the name of a form and its draft. Clients go on seeing what was published last, until the draft is published too.
         */
        readonly post: operations["change_form"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/forms/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a form
         * @description Adds a waiver or questions for clients, as a draft. Nobody sees it until it is published and asked for.
         */
        readonly post: operations["create_form"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/forms/office": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The forms for clients
         * @description The waivers and questions that clients are asked for before a visit, with what is published and what is still a draft.
         */
        readonly get: operations["list_forms"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/forms/publish": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Publish a form
         * @description Puts the draft of a form before clients from now on. If its meaning changed, everyone fills it in again before their next visit. It takes the text of the draft once more, and is refused if the draft says something else.
         */
        readonly post: operations["publish_form"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/forms/services/set": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Say when a form is asked
         * @description Asks clients for a form before every visit, before visits of some services, or not at all.
         */
        readonly post: operations["set_form_services"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/gift-cards/code": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The code of a gift card
         * @description The code of a gift card, for whoever bought it, and for the desk if it was sold there. Whoever has the code can use the card.
         */
        readonly get: operations["get_gift_card_code"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/gift-cards/use": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Use a gift card
         * @description Turns a gift card into credit of the person who asks. It happens once, with the whole amount. The credit pays for what the same merchant sells. On the web, it does not pay for memberships.
         */
        readonly post: operations["use_gift_card"];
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
    readonly "/api/v1/instructors/set": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Describe an instructor
         * @description Writes what clients see about someone who teaches, and whether they see it at all.
         */
        readonly post: operations["set_instructor"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/instructors/staff": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Who can teach here
         * @description Everyone with a role in a studio, with what clients see about them.
         */
        readonly get: operations["list_staff"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/locations/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove an address
         * @description Removes a location and its rooms.
         */
        readonly post: operations["archive_location"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/locations/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change an address
         * @description Replaces the name and the address of a location.
         */
        readonly post: operations["change_location"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/locations/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add an address
         * @description Adds an address to a studio.
         */
        readonly post: operations["create_location"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing-emails/stop": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Stop news by email
         * @description Takes back the yes to news and offers by email, with the link at the end of one. It works without signing in, and for everyone whose emails go to the same address.
         */
        readonly post: operations["stop_marketing"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/calendar": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The marketing calendar
         * @description The plans and posts between two days, also posts that wait for approval with a time.
         */
        readonly get: operations["marketing_calendar"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/campaigns": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Emails to clients
         * @description The newest emails to groups of clients, with their words, who they are for, and how many people they went to.
         */
        readonly get: operations["list_campaigns"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/campaigns/audience": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * How many people an email would reach
         * @description How many people fit the group of an email as it was saved, how many of them agreed to marketing email, and how many emails would go out now.
         */
        readonly get: operations["count_audience"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/campaigns/cancel": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Cancel an email to clients
         * @description Stops an email for good. If it has begun to go out, whoever has not got it yet never will.
         */
        readonly post: operations["cancel_campaign"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/campaigns/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change an email to clients
         * @description Replaces the words of an email that has not begun to go out, and who it is for. One that was approved is a draft again.
         */
        readonly post: operations["change_campaign"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/campaigns/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Write an email to clients
         * @description Writes an email to a group of clients. Nothing goes out before someone approves it for a time, and only people who agreed to marketing email get it.
         */
        readonly post: operations["create_campaign"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/campaigns/schedule": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Approve an email to clients and send it
         * @description Approves an email as it is, to go out at once or at a time. It goes to everyone who fits its group then and agreed to marketing email.
         */
        readonly post: operations["schedule_campaign"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/channels": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Channels
         * @description The pages and profiles where the studio posts, with their weekly posting times.
         */
        readonly get: operations["list_channels"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/channels/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a channel
         * @description Removes a channel that has no posts waiting, and cancels its drafts and what did not go out. What was posted there stays in the history.
         */
        readonly post: operations["archive_channel"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/channels/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a channel
         * @description Replaces the name and the link of a channel.
         */
        readonly post: operations["change_channel"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/channels/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a channel
         * @description Adds a page or profile at a social network. Posts for it can be planned at once; a person posts them by hand until the network is connected.
         */
        readonly post: operations["create_channel"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/channels/set-posting-times": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Set the weekly posting times
         * @description Replaces all weekly times of a channel. Posts that are planned already keep their time.
         */
        readonly post: operations["set_posting_times"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/codes": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Discount codes for marketing
         * @description The discount codes of the studios where the caller does marketing, whether each works now, and the marketing plan it belongs to.
         */
        readonly get: operations["list_marketing_codes"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/codes/results": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What discount codes brought in
         * @description How many sales and new clients each discount code brought, and the money that came in, in the studios where the caller does marketing.
         */
        readonly get: operations["code_results"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/codes/set-plan": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Put a discount code in a plan
         * @description Says which marketing plan a discount code belongs to. Sales with the code then count for that plan, also those of before. What the code does stays the same.
         */
        readonly post: operations["set_plan_of_code"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/experiments": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * A/B tests
         * @description The tests, the newest first, with who saw which version, how many reached the goal, and what the counts say so far.
         */
        readonly get: operations["list_experiments"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/experiments/cancel": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Cancel an A/B test
         * @description Ends the test without a winner. Everyone sees what was there before.
         */
        readonly post: operations["cancel_experiment"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/experiments/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change an A/B test
         * @description Replaces everything about a test that was never started. After the start its versions stay as they are, or its counts would mean nothing.
         */
        readonly post: operations["change_experiment"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/experiments/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Make an A/B test
         * @description Makes a test of two to four versions of one part of the site. Nobody sees it before it is started. Prices cannot be tested.
         */
        readonly post: operations["create_experiment"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/experiments/decide": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * End an A/B test with a winner
         * @description Ends the test and shows everyone the version that was picked, until another test runs in that place.
         */
        readonly post: operations["decide_experiment"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/experiments/foresee": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * How long an A/B test will take
         * @description Says how many days a test needs to find a change of a fifth, from the visitors a week and how many of them reach the goal. A test whose shares move can take longer. Advise against one that is not worth it.
         */
        readonly get: operations["foresee_experiment"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/experiments/pause": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Pause an A/B test
         * @description Shows everyone what was there before, and counts no new visitors.
         */
        readonly post: operations["pause_experiment"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/experiments/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Start an A/B test
         * @description Shows the versions to visitors, or goes on after a pause. One test at a time for each part of the site.
         */
        readonly post: operations["start_experiment"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/feeds": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Feeds for websites
         * @description The feeds that show posts of a channel on the studio's own website.
         */
        readonly get: operations["list_feeds"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/feeds/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a feed
         * @description Changes what a feed shows and how. Websites that have it follow within minutes.
         */
        readonly post: operations["change_feed"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/feeds/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Make a feed for a website
         * @description Makes a feed of what was posted to a channel. Nobody sees it before it is put on a website.
         */
        readonly post: operations["create_feed"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/feeds/hide": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Hide a post in a feed
         * @description Leaves one post out of a feed, or shows it again. The post stays at the network.
         */
        readonly post: operations["hide_feed_post"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/feeds/posts": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Posts that a feed can show
         * @description The posts a feed can show, the newest first, also those that are hidden and some more than it has room for.
         */
        readonly get: operations["list_feed_posts"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/feeds/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a feed
         * @description Removes a feed for good. A website that still asks for it shows what it has in its place.
         */
        readonly post: operations["remove_feed"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/ideas": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Ideas
         * @description The ideas for posts, the newest first, each with the number of posts made from it.
         */
        readonly get: operations["list_ideas"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/ideas/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Put an idea away
         * @description Takes an idea off the list. Posts made from it stay.
         */
        readonly post: operations["archive_idea"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/ideas/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change an idea
         * @description Replaces the title, note and plan of an idea.
         */
        readonly post: operations["change_idea"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/ideas/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Note an idea
         * @description Notes an idea for a post.
         */
        readonly post: operations["create_idea"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/links": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Short links
         * @description The short links with the pages they lead to and how often each was opened.
         */
        readonly get: operations["list_short_links"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/links/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Lead a short link elsewhere
         * @description Leads a short link to another page. What is already posted or printed leads there too.
         */
        readonly post: operations["change_short_link"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/links/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Make a short link
         * @description Makes a short link to a page, for a post, an email or a printed code. It counts how often it is opened and tells the page where the visitor came from.
         */
        readonly post: operations["create_short_link"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/media": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Pictures and clips
         * @description The pictures and clips for posts, the newest first, with their descriptions, tags and whether the people in them agreed to be shown.
         */
        readonly get: operations["list_media"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/media/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Describe a picture or clip
         * @description Replaces the title, the description for screen readers, the credit, the tags, and whether the people in it agreed to be shown. Only a person may say that they agreed, or that nobody is shown.
         */
        readonly post: operations["change_media"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/media/clips/start": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Start a clip
         * @description Begins to take in an MP4 or MOV video. Says in how many parts to send it.
         */
        readonly post: operations["start_clip"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/media/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a picture or clip
         * @description Deletes a picture or clip for good. Not one that a post still needs.
         */
        readonly post: operations["remove_media"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/networks": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What each network takes
         * @description For each social network: the kinds of posts, how long a text may be, how many pictures or seconds of video, and how many posts in a day.
         */
        readonly get: operations["list_networks"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/plans": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Marketing plans
         * @description The plans with their goals and dates, by their first day.
         */
        readonly get: operations["list_marketing_plans"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/plans/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Put a marketing plan away
         * @description Takes a plan off the list. Its posts stay as they are.
         */
        readonly post: operations["archive_marketing_plan"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/plans/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a marketing plan
         * @description Replaces the name, goal and dates of a plan. The tag in its links stays.
         */
        readonly post: operations["change_marketing_plan"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/plans/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Make a marketing plan
         * @description Makes a plan with a goal and dates, to which posts can belong.
         */
        readonly post: operations["create_marketing_plan"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/plans/result": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What a marketing plan brought in
         * @description How often the links of a plan were opened, and how many new accounts, bookings, sales and new clients came from people who followed them, by where the links stand. Sales with a discount code of the plan count too, with the money that came in. Sales are those of the studios where the caller does marketing.
         */
        readonly get: operations["plan_result"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/posts": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Posts
         * @description The posts, the newest first, also those without a time. They can be narrowed to a state, a plan or an idea.
         */
        readonly get: operations["list_posts"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/posts/approve": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Approve a post
         * @description Approves the words of a post as they are, and plans it for a time, for the next free one, or for the time that was asked for.
         */
        readonly post: operations["approve_post"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/posts/ask-approval": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Ask for approval of a post
         * @description Asks someone who may approve to look at a draft, for a time or for the next free one. The time is kept for it.
         */
        readonly post: operations["ask_post_approval"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/posts/cancel": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Cancel a post
         * @description Takes a post that is not out yet off the calendar. A change of its words makes it a draft again.
         */
        readonly post: operations["cancel_post"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/posts/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a post
         * @description Replaces the words of a post that is not out yet. If they were approved before, it asks for approval again and keeps its time.
         */
        readonly post: operations["change_post"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/posts/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Write a post
         * @description Writes a draft for each of the channels. The answer says what each network would refuse. Nothing goes out before a person approves it.
         */
        readonly post: operations["create_posts"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/posts/mark-posted": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Say that a post is out
         * @description Notes that a person has posted an approved post by hand, and where it stands.
         */
        readonly post: operations["mark_posted"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/posts/move": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Move a post
         * @description Gives another time to a post that waits for approval or for its time. What was approved stays approved.
         */
        readonly post: operations["move_post"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/marketing/posts/send-back": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Send a post back
         * @description Gives a post back to its author with a note on what should change.
         */
        readonly post: operations["send_post_back"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Who is signed in
         * @description The name and roles of the person who asks.
         */
        readonly get: operations["get_me"];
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
         * @description What the caller still has to pay for private sessions, their own or of someone they pay for, the oldest first. Pay one with `pay_my_bill`. What is owed for a membership is with the membership.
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
    readonly "/api/v1/me/consents": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What I agreed to
         * @description Whether the person who asks agreed to get news and offers by email.
         */
        readonly get: operations["get_my_consents"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/consents/set": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Choose whether I get news by email
         * @description Says yes or no to news and offers by email, for the person who asks. Emails about their own bookings come either way.
         */
        readonly post: operations["set_my_consents"];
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
    readonly "/api/v1/me/forms": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * My forms
         * @description What the person who asks, or someone they look after, still has to fill in before what they have booked, and what they have signed.
         */
        readonly get: operations["list_my_forms"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/forms/one": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * A form I signed
         * @description A form as the person who asks, or someone they look after, filled it in. A guardian sees sensitive answers only if they gave them.
         */
        readonly get: operations["get_my_form"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/forms/sign": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Fill in a form
         * @description Keeps the answers of the person who asks, or of someone they look after, and their name under a waiver. Sensitive answers are only for the instructor and for staff who may see them.
         */
        readonly post: operations["sign_form"];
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
    readonly "/api/v1/me/memberships/end": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Leave
         * @description Ends a membership of the caller after the days that are paid for, and after the months they agreed to stay. While they are past due, they pay first or ask the studio.
         */
        readonly post: operations["end_my_membership"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/memberships/freeze": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Freeze my membership
         * @description Stops a membership of the caller for some days, as far as its rules allow.
         */
        readonly post: operations["freeze_my_membership"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/memberships/keep": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Stay after all
         * @description Takes back that a membership of the caller ends, before its last day.
         */
        readonly post: operations["keep_my_membership"];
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
         * @description Begins to pay a bill of the caller by card, for a private session or for a period of a membership. Go on with it as with a checkout. For a membership the page must say that the card is kept, and that the membership is charged to it from now on.
         */
        readonly post: operations["pay_my_bill"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/memberships/unfreeze": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * End the freeze of my membership
         * @description A membership of the caller goes on today. A freeze that is only planned is called off.
         */
        readonly post: operations["unfreeze_my_membership"];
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
    readonly "/api/v1/me/places": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * My places
         * @description The addresses that the person who asks, or someone they look after, keeps for private sessions at their place.
         */
        readonly get: operations["list_my_places"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/places/add": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Keep a place of mine
         * @description Keeps an address of the person who asks, or of someone they look after, for private sessions that are held at the client's place. Only they and the staff of a session there see it.
         */
        readonly post: operations["add_my_place"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/me/places/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a place of mine
         * @description Deletes an address for good. It is refused while something is booked or asked for there.
         */
        readonly post: operations["remove_my_place"];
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
    readonly "/api/v1/memberships/end": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * End a membership
         * @description Ends a membership as agreed, after the days that are paid for, or today. Nothing is paid back. If it ends today, what is still owed for it is let go.
         */
        readonly post: operations["end_membership"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/memberships/freeze": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Freeze a membership
         * @description Stops a membership for some days. Its passes cannot be used in that time and nothing is billed. The paid days it takes are given back after it.
         */
        readonly post: operations["freeze_membership"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/memberships/keep": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Keep a membership after all
         * @description Takes back that a membership ends, before its last day.
         */
        readonly post: operations["keep_membership"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/memberships/resume-billing": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Go on billing
         * @description Goes on billing a membership after it stood still. The periods that are over are not charged.
         */
        readonly post: operations["resume_billing"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/memberships/unfreeze": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * End the freeze of a membership
         * @description The membership goes on today. A freeze that is only planned is called off.
         */
        readonly post: operations["unfreeze_membership"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/memberships/waive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Let go of what a member owes
         * @description Nobody has to pay for this period of a membership any more. It is no income. If nothing else is owed for too long, the member can use the membership again.
         */
        readonly post: operations["waive_period"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/money/cash": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The cash drawer
         * @description What should be in the cash drawer of a studio by the books, and the last times it was counted.
         */
        readonly get: operations["get_cash_drawer"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/money/cash/count": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Count the cash drawer
         * @description Says how much is in the cash drawer of a studio, and how much of it was then taken to the bank. The books follow the count. What is missing is a cost.
         */
        readonly post: operations["count_cash"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/money/close-month": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Close a month
         * @description Closes the books up to the last day of a month that is over. Nothing can be written there afterwards: a later correction is dated on the day it is made. It cannot be undone.
         */
        readonly post: operations["close_month"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/money/credit": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Give a client credit
         * @description Gives a client credit for nothing, such as for a bad day, or takes some back. They can spend it at the studios of the same merchant. In the books it is a cost. To pay back something that was bought, use a refund.
         */
        readonly post: operations["change_credit"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/money/payouts": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What Stripe paid out
         * @description What the Stripe account of a merchant sent to its bank, what is still in it, and what a person has to look at there: disputes, refunds that were made at Stripe itself, and what we do not know.
         */
        readonly get: operations["list_payouts"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/money/refund": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Pay money back
         * @description Pays back some or all of the money for one thing, or of a tip. If it was paid by card, Stripe sends it to that card, which may take days. It can also become credit, which the client spends here later. Money in any other way has to be given by hand, and this notes it. A client who keeps the pass has a cheaper one. If the pass ends, no coming booking may use it. A gift card that nobody used ends, and all that the payment paid for it goes back.
         */
        readonly post: operations["refund_order"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/money/statement": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Income, costs, and what is owed
         * @description What a merchant earned and spent over some days, and what it has and owes at the end of them. A pass counts as income when it is used, not when it is sold.
         */
        readonly get: operations["money_statement"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/money/unused": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Money that has to go back
         * @description Payments by card that came too late to give anything for them, and are not back at the client yet. They go back by themselves. One that stays needs a look at Stripe.
         */
        readonly get: operations["list_unused_money"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/money/unused/returned": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Note that money went back
         * @description Says that a payment which came too late went back in another way, at Stripe itself or by hand. It is not sent back again. It does not move any money.
         */
        readonly post: operations["note_money_returned"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/passes/end": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Take a pass away
         * @description Ends a pass for good, without paying anything back. It is refused while a coming booking uses the pass: cancel that first.
         */
        readonly post: operations["end_pass"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/passes/end-day": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change the last day of a pass
         * @description Sets the last day of a pass, today or later. One that ran out can be used again. One that has not started yet starts today. A frozen pass must be unfrozen first.
         */
        readonly post: operations["set_pass_end"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/passes/freeze": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Freeze a pass
         * @description Stops a pass for a while, such as during an illness. Nothing can be booked with it, and it lasts longer by the days it was frozen. What is booked already stays.
         */
        readonly post: operations["freeze_pass"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/passes/give": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Give a pass
         * @description Gives someone a visit or a pack for nothing, also one that is not on sale. It starts today, or with its first use if the product says so.
         */
        readonly post: operations["give_pass"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/passes/unfreeze": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Unfreeze a pass
         * @description Lets someone use a frozen pass again. Its last day moves by the days it was frozen.
         */
        readonly post: operations["unfreeze_pass"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/passes/visits": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add visits to a pass, or take some away
         * @description Changes how many visits are left. What was paid for the pass is then spread over the new number. Nothing is paid back.
         */
        readonly post: operations["change_pass_visits"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/payment-methods": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * My saved cards
         * @description The cards that the caller lets the studio keep, and which one memberships are charged to. Only the last four digits are known.
         */
        readonly get: operations["list_my_cards"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/payment-methods/check": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Ask which cards were saved
         * @description Asks Stripe which cards of the caller it keeps for the business of this studio. A new one is used for memberships from now on, and a bill that failed before is charged to it.
         */
        readonly post: operations["check_my_cards"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/payment-methods/form": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The form to save a card in
         * @description What a page needs to show the form of Stripe that saves a card of the caller, without paying now. The page must say that memberships are charged to it from now on, also a bill that failed before. Nothing of the answer is stored.
         */
        readonly get: operations["get_save_card_form"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/payment-methods/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Forget a card
         * @description Forgets a card of the caller, here and at Stripe. If memberships were charged to it, the card that was saved last takes its place, and a bill that failed before is charged to that one at once. Without another one, their bills wait until they are paid in another way.
         */
        readonly post: operations["remove_my_card"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/payment-methods/use": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Pay memberships with this card
         * @description From now on the memberships that the caller pays for there are charged to this card. A bill that failed with the card before is charged to it at once.
         */
        readonly post: operations["use_my_card"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Look people up
         * @description Everyone by family name, those with a tag, or those a search finds by name, email or the end of a phone number.
         */
        readonly get: operations["list_people"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Archive a person
         * @description Leaves someone out of the lists and signs them out for good. What they did here stays, and they can be brought back. Whoever holds a role loses that first, and what they have booked is cancelled first.
         */
        readonly post: operations["archive_person"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/bookings": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The bookings of a client
         * @description What one person has booked or waits for, and their last visits.
         */
        readonly get: operations["list_client_bookings"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a person
         * @description Replaces the name, pronouns, day of birth and language of someone.
         */
        readonly post: operations["change_person"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/consents": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What a client agreed to
         * @description Whether a person agreed to get news and offers by email, how we know, and since when.
         */
        readonly get: operations["get_person_consents"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/consents/set": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Write down what a client agreed to
         * @description Notes a yes or no to news and offers by email that a person gave to someone who works here. If they said no themselves, only they can say yes again.
         */
        readonly post: operations["set_person_consents"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/contacts/add": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add an email or a phone number
         * @description Adds a way to reach someone. An email signs them in only once they have proven it is theirs.
         */
        readonly post: operations["add_contact"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/contacts/make-main": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Choose the main email or phone number
         * @description Messages go to it from now on.
         */
        readonly post: operations["make_main_contact"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/contacts/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove an email or a phone number
         * @description Removes a way to reach someone. If it was the main one, another takes its place.
         */
        readonly post: operations["remove_contact"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a person
         * @description Adds someone, with an email and a phone number if they gave one. Look them up first, because they may be here already.
         */
        readonly post: operations["create_person"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/credit": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The credit of a client
         * @description What a client has to spend, at each merchant, and how it came and went.
         */
        readonly get: operations["list_client_credit"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/forms": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The forms of a client
         * @description Which forms a client has signed, and which are missing for what they have booked. Without the answers. Instructors see those of the people in their own sessions.
         */
        readonly get: operations["list_client_forms"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/forms/on-paper": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Note a form signed on paper
         * @description Notes that the desk saw this form signed on paper, so the client is not asked for it again.
         */
        readonly post: operations["note_paper_form"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/forms/one": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * A form a client signed
         * @description A form as a client filled it in. Sensitive answers are only for the instructor of what they booked, and for staff who may see them.
         */
        readonly get: operations["get_client_form"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/guardians/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Stop looking after another
         * @description The person no longer books or pays for the other.
         */
        readonly post: operations["remove_guardian"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/guardians/set": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Let someone look after another
         * @description Lets a person book or pay for another, such as a parent for a child. The other no longer signs in alone.
         */
        readonly post: operations["set_guardian"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/memberships": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The memberships of a client
         * @description What a person is a member of or pays for, the newest first. What it costs and what is owed is only there for staff who see the sales of its studio.
         */
        readonly get: operations["list_client_memberships"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/one": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * One person
         * @description What the company knows about one person: how to reach them, their family here, tags and levels.
         */
        readonly get: operations["get_person"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/orders": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What a client bought
         * @description The last 50 orders that a person paid for, or got something from.
         */
        readonly get: operations["list_client_orders"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/passes": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The passes of a client
         * @description The passes of one person, with the visits that are left.
         */
        readonly get: operations["list_client_passes"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/places": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The places of a client
         * @description What a client calls the places where private sessions can be held, and how long the way takes. Without the addresses. Instructors see those of their own clients.
         */
        readonly get: operations["list_client_places"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/places/add": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Keep a place of a client
         * @description Keeps an address of a client for private sessions that are held there, and how long the way takes. Afterwards only the client and the staff of a session there see the address.
         */
        readonly post: operations["add_client_place"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/places/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a place of a client
         * @description Deletes an address of a client for good. It is refused while something is booked or asked for there.
         */
        readonly post: operations["remove_client_place"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/places/travel": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Say how long the way to a client takes
         * @description Sets the minutes that the calendar of the instructor is blocked before and after a private session at a client's place. What is booked keeps the time it has. It is refused while a time there is offered. The answer names the days on which a standing time there cannot be, now that the way is longer. Instructors can do it for their own clients.
         */
        readonly post: operations["set_travel_time"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/restore": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Bring a person back
         * @description Puts someone who was archived back in the lists.
         */
        readonly post: operations["restore_person"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/tags/add": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Tag a person
         * @description Puts a tag on someone.
         */
        readonly post: operations["tag_person"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/people/tags/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Take a tag off a person
         * @description Takes a tag off someone.
         */
        readonly post: operations["untag_person"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/places": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Studios and rooms
         * @description Every studio with its addresses and rooms, also those that are not open.
         */
        readonly get: operations["list_places"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/prices/end": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * End a price
         * @description Ends a price now, or takes back one that has not begun. Without any price for them, people cannot buy the product.
         */
        readonly post: operations["end_price"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/prices/set": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Set a price
         * @description Adds a price for everyone, for new clients or for people with a tag, from now or from a later moment, and until an end if it has one. A buyer gets the lowest price that is for them. A price without an end takes the place of the one before it. One with an end stands beside it, so it can only make something cheaper for a while.
         */
        readonly post: operations["set_price"];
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
    readonly "/api/v1/products/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Stop selling something for good
         * @description Removes a product from what is sold. Whoever has it keeps it, and a membership goes on. A private service that is paid for with it needs another product first.
         */
        readonly post: operations["archive_product"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/products/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change something that is sold
         * @description Replaces what a product is, says and covers, and whether it is on sale. Its kind stays. Once someone has it, its terms and its level stay too and it can only cover more: make a new product for other terms.
         */
        readonly post: operations["change_product"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/products/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add something to sell
         * @description Adds a visit, a pack, a membership, a course, a gift card, a thing, a fee or a room by the hour, with its price for everyone. A fee is never on the public list, so it cannot be on sale. Other prices can be added after.
         */
        readonly post: operations["create_product"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/products/office": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Everything that is sold
         * @description Visits, packs, memberships, courses, gift cards and things, with what they cover and with their prices now and later. Also those that are not on sale.
         */
        readonly get: operations["list_products"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/projects/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a project
         * @description Replaces the name, dates, lead and state of a project. Its tasks stay as they are, also when it is done or dropped.
         */
        readonly post: operations["change_project"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/projects/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Start a project
         * @description Starts something larger, to which several tasks belong. Give each task the project to see how far it is.
         */
        readonly post: operations["create_project"];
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
    readonly "/api/v1/roles": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The roles there are
         * @description The roles that every company has, those that this one made, and what a role can hold.
         */
        readonly get: operations["list_roles"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/roles/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a role
         * @description Removes a role that the company made, once nobody holds it.
         */
        readonly post: operations["archive_role"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/roles/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a role
         * @description Replaces the name and the permissions of a role that the company made. It counts at once for everyone who holds it.
         */
        readonly post: operations["change_role"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/roles/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Make a role
         * @description Makes a role with a name and the permissions the company picks. It can never hold what is only for owners and admins.
         */
        readonly post: operations["create_role"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/rooms/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a room
         * @description Removes a room. What was held there stays in the history.
         */
        readonly post: operations["archive_room"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/rooms/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a room
         * @description Replaces the name of a room and how many people fit.
         */
        readonly post: operations["change_room"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/rooms/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a room
         * @description Adds a room to a location.
         */
        readonly post: operations["create_room"];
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
    readonly "/api/v1/schedule/office": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The schedule for staff
         * @description Everything a studio holds between two days, also drafts, with its places, room and instructor.
         */
        readonly get: operations["get_office_schedule"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/series": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * What repeats
         * @description What a studio holds every week, or every few weeks, and still goes on.
         */
        readonly get: operations["list_series"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/series/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change what repeats
         * @description Changes a series from a day on. It goes on as a new series. A booked time that has no day in it is cancelled, and the visit is given back. What was changed on a single time by hand stays.
         */
        readonly post: operations["change_series"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/series/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Plan what repeats
         * @description Plans something for certain days of the week. It is refused if its room or instructor is taken on any day of the next four months, or if it would ever meet a client's standing time.
         */
        readonly post: operations["create_series"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/series/end": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * End what repeats
         * @description Takes every time after a last day out of the schedule. One that somebody booked is cancelled, and they get the visit back.
         */
        readonly post: operations["end_series"];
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
    readonly "/api/v1/services/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove from the offer
         * @description Removes a service, so it can no longer be planned or found.
         */
        readonly post: operations["archive_service"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/services/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change what is offered
         * @description Replaces what is said about a service, its length and its places. Times that are planned already stay as they are.
         */
        readonly post: operations["change_service"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/services/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add to the offer
         * @description Adds a kind of class, course or private session.
         */
        readonly post: operations["create_service"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sessions/cancel": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Cancel one time
         * @description Cancels one time and gives its room and instructor back. Everyone who booked it gets the visit back. It stays in the schedule as cancelled.
         */
        readonly post: operations["cancel_session"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sessions/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change one time
         * @description Replaces the day, time, places, room and instructor of one time. The rest of its series stays as it is.
         */
        readonly post: operations["change_session"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sessions/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Plan one time
         * @description Plans a class, workshop or course once. A room and an instructor are never in two places at the same time.
         */
        readonly post: operations["create_session"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sessions/open": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Show a draft
         * @description Shows a planned time to everyone.
         */
        readonly post: operations["open_session"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/set-up": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Set up a new instance
         * @description Makes the company, its first studio and its owner, and signs the owner in. It works once, with the code the installer showed.
         */
        readonly post: operations["set_up"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sign-in-providers": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Services to sign in with
         * @description The other services that people could sign in with, which are on, and the address to enter at each.
         */
        readonly get: operations["list_sign_in_providers"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sign-in-providers/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Turn off a service to sign in with
         * @description Forgets the company's secret at the other service. People who used it sign in with an emailed code.
         */
        readonly post: operations["remove_sign_in_provider"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sign-in-providers/set": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Turn on a service to sign in with
         * @description Keeps the company's client id and secret at the other service. The secret is sealed and never shown again.
         */
        readonly post: operations["set_sign_in_provider"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sites": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The studio's websites
         * @description The studio's own websites that use Openmind: at which addresses, and what a visitor may do there.
         */
        readonly get: operations["list_sites"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sites/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a website
         * @description Replaces the name and the addresses of a website, and what a visitor may do there. Whoever is signed in at an address that is taken away is signed out there.
         */
        readonly post: operations["change_site"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sites/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a website
         * @description Lets the pages at some web addresses speak for the studio: sign visitors in with an emailed code, book, and take payments in our payment box. Any script on those pages can do the same for a visitor who is signed in there.
         */
        readonly post: operations["create_site"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sites/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a website
         * @description Its pages can show what anyone may see, and no longer sign in, book or sell. Whoever is signed in there is signed out. The website itself stays as it is.
         */
        readonly post: operations["remove_site"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sites/session/allow": {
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
         * @description The person who is signed in here also signs in on the website that sent them. The answer is the address to go back to, with a code in it that only that page can use, once and for two minutes.
         */
        readonly post: operations["allow_site_sign_in"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/sites/session/asked": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Which website asks for a sign-in
         * @description Names the website that sent the person to our page to sign in there.
         */
        readonly get: operations["get_site_sign_in_asked"];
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
    readonly "/api/v1/studios/booking-rules/set": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change the rules for bookings
         * @description Replaces the rules of a studio. They count at once, also for what is booked already.
         */
        readonly post: operations["set_booking_rules"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/studios/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a studio
         * @description Replaces a studio's name, style, time zone and language. Its address on the web stays.
         */
        readonly post: operations["change_studio"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/studios/close": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Close a studio
         * @description Hides a studio. It can be opened again.
         */
        readonly post: operations["close_studio"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/studios/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a studio
         * @description Adds a studio. Only staff see it until it is opened.
         */
        readonly post: operations["create_studio"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/studios/open": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Open a studio
         * @description Shows a studio to everyone.
         */
        readonly post: operations["open_studio"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tags": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The tags for people
         * @description The tags that staff can put on people.
         */
        readonly get: operations["list_tags"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tags/archive": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Remove a tag
         * @description Removes a tag from everyone who has it.
         */
        readonly post: operations["archive_tag"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tags/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a tag
         * @description Replaces the name and the color of a tag.
         */
        readonly post: operations["change_tag"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tags/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a tag
         * @description Adds a tag that staff can put on people.
         */
        readonly post: operations["create_tag"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tasks/change": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Change a task
         * @description Replaces everything about a task but its column. What was before stays in its log.
         */
        readonly post: operations["change_task"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tasks/closed": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Finished tasks
         * @description The tasks of a studio that were finished or given up, the newest first, 50 at a time.
         */
        readonly get: operations["list_closed_tasks"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tasks/comment": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Say something about a task
         * @description Adds a comment to a task, for everyone who works with the board.
         */
        readonly post: operations["comment_on_task"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tasks/create": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a task
         * @description Adds a task to the board of a studio, at the end of a column. Use the backlog for what is worth doing but not planned yet. Without a person, nobody has it yet.
         */
        readonly post: operations["create_task"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tasks/move": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Move a task
         * @description Brings a task to another column, lane or place. Give it the lane it has now to keep it. `done` finishes it, `cancelled` gives it up, and both can be taken back. A task that needs a review is finished only by someone who may look over the work of others.
         */
        readonly post: operations["move_task"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tasks/one": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * One task
         * @description A task with everything that was said about it and changed, the oldest first.
         */
        readonly get: operations["get_task"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tax-rates": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Tax rates
         * @description The tax rates that products can name, also those that are over.
         */
        readonly get: operations["list_tax_rates"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tax-rates/add": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Add a tax rate
         * @description Adds a tax rate that products can name. With a name that is there already it plans a change: products that name the old rate follow on that day. Ask whoever keeps the books which rate is due: this is not tax advice.
         */
        readonly post: operations["add_tax_rate"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/tax-rates/end": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * End a tax rate
         * @description Sets the last day of a tax rate, today or later. The day before it begins takes back one that has not begun. Give the products that name it another rate, or they are sold without tax from the next day on. For a change of the rate, add a new one with the same name instead.
         */
        readonly post: operations["end_tax_rate"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/team": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * Who works here
         * @description Everyone who holds a role, with their roles.
         */
        readonly get: operations["list_team"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/team/give-role": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Give someone a role
         * @description Gives a role to someone, in one studio or in the whole company. Nobody can give more than they have, and only an owner makes another owner.
         */
        readonly post: operations["give_role"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/team/take-role": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Take a role away
         * @description Takes a role away from someone. It counts at once. The last owner stays.
         */
        readonly post: operations["take_role"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/time-cards": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The time cards of a studio
         * @description How much everyone who works in a studio wrote down in one week, with the classes they give, and every week that waits to be approved.
         */
        readonly get: operations["list_time_cards"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/time-cards/approve": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Approve a week
         * @description Says that a week that was sent is right. Nobody changes it after that, unless it is given back.
         */
        readonly post: operations["approve_week"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/time-cards/give-back": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Give a week back
         * @description Opens a week again that was sent or approved, and says what is wrong with it.
         */
        readonly post: operations["give_back_week"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/time-cards/limits": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Say how much someone works
         * @description Sets how long a normal week of someone is, and the longest one, both with the classes they give. A longer week is not refused, but needs a reason.
         */
        readonly post: operations["set_hour_limits"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/time-cards/lines/remove": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Take time off a card
         * @description Takes a line off a time card. A week that was sent has to be sent again after it.
         */
        readonly post: operations["remove_time_line"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/time-cards/lines/save": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Write time down
         * @description Adds time to a card, for a task or for something else, or replaces what a line says. Not for classes, which count by themselves, and not for the front desk. Time for a task that waits to be begun begins it. A week that was sent has to be sent again after a change.
         */
        readonly post: operations["save_time_line"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/time-cards/one": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * A time card
         * @description What someone did in one week outside of classes and the front desk, and what time can be written for. Without a person, it is the caller's own.
         */
        readonly get: operations["get_time_card"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/time-cards/pay-hours": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The hours of a pay period
         * @description Every line that was written in the pay period of a day, with whether its week is approved. Classes and the front desk are not in it.
         */
        readonly get: operations["get_pay_hours"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/time-cards/pay-period": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Say how often the studio pays
         * @description Sets how many weeks a pay period has, and the Monday that one of them begins on. All others follow from it.
         */
        readonly post: operations["set_pay_period"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/time-cards/send": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Send a week
         * @description Says that a week is complete, so that a manager can approve it. A week that is longer than the longest one should be needs a reason, and is never refused for its length. For someone else, such as one who has left, only those who look after the team can do it.
         */
        readonly post: operations["send_week"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/upkeep/backups": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * The backups
         * @description The copies of the company's data, and whether a restore of them was tried.
         */
        readonly get: operations["list_backups"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/upkeep/backups/compare": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        /**
         * A backup beside today
         * @description How much a backup holds of each thing, and how much there is now.
         */
        readonly get: operations["compare_backup"];
        readonly put?: never;
        readonly post?: never;
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/upkeep/backups/make": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Make a backup now
         * @description Copies all of the company's data now, and not only tonight.
         */
        readonly post: operations["make_backup"];
        readonly delete?: never;
        readonly options?: never;
        readonly head?: never;
        readonly patch?: never;
        readonly trace?: never;
    };
    readonly "/api/v1/upkeep/backups/try": {
        readonly parameters: {
            readonly query?: never;
            readonly header?: never;
            readonly path?: never;
            readonly cookie?: never;
        };
        readonly get?: never;
        readonly put?: never;
        /**
         * Try a backup
         * @description Restores a backup in an empty database of its own, to see that it works. The company's own data stays as it is.
         */
        readonly post: operations["try_backup"];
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
            readonly pass_id: string | null;
            readonly request_id: string;
            /**
             * Format: uint32
             * @description Of the request, as it was read.
             */
            readonly version: number;
        };
        readonly AccessAsked: (components["schemas"]["AccessInfo"] & {
            /** @constant */
            readonly type: "ask";
        }) | {
            readonly address: string;
            /** @constant */
            readonly type: "back";
        };
        readonly AccessInfo: {
            /** @description The name the program gives itself. Nobody checked it. */
            readonly program: string;
            /** @description Where to send the person if they say no. */
            readonly refuse_address: string;
            readonly returns_to: components["schemas"]["ReturnPlace"];
            /** @description What it asks for, and what is of use for this person. */
            readonly scopes: readonly components["schemas"]["ApiScope"][];
            /** @description The site that describes it. `None` for one that the company wrote down. */
            readonly site?: string | null;
        };
        readonly AccountState: ("working" | "paused" | "removed") | "connecting" | "needs_sign_in";
        /** @description The same for a client, by the desk. */
        readonly AddClientPlace: {
            readonly address: string;
            readonly label: string;
            readonly person_id: string;
            readonly studio_id: string;
            /**
             * Format: uint16
             * @description How long the way there takes. It is also added for the way back.
             * @default 0
             */
            readonly travel_minutes: number;
        };
        readonly AddContact: {
            readonly address: components["schemas"]["ContactAddress"];
            readonly person_id: string;
        };
        /** @description One more session of a course, for example instead of one that was cancelled. */
        readonly AddCourseSession: {
            readonly course_run_id: string;
            /** @description Such as `2027-01-05`. */
            readonly day: string;
            readonly plan: components["schemas"]["Plan"];
            readonly studio_id: string;
        };
        /** @description Keeps a place of the caller, or of someone they look after. */
        readonly AddMyPlace: {
            /** @description With all that is needed to find the door. At most 500 characters. */
            readonly address: string;
            /** @description What they call it, such as "Home". Staff see it. */
            readonly label: string;
            /** @default null */
            readonly person_id: string | null;
        };
        /** @description For a program that does not describe itself at an address of its own. */
        readonly AddProgram: {
            readonly name: string;
            readonly redirect_uris: readonly string[];
        };
        readonly Address: {
            readonly city: string;
            /** @description Two letters, such as `US`. */
            readonly country: string;
            /** @description The street and number, and what else stands above the city. */
            readonly lines: readonly string[];
            /** @default  */
            readonly postal_code: string;
            /**
             * @description A state or province, where addresses have one.
             * @default
             */
            readonly region: string;
        };
        /**
         * @description A name that is there already gets a new version from that day on. Products that name the old one
         *     follow by themselves.
         */
        readonly AddTaxRate: {
            readonly from: string;
            /** @default null */
            readonly merchant_id: string | null;
            /** @description Such as "City sales tax". */
            readonly name: string;
            /** Format: uint32 */
            readonly rate_millionths: number;
        };
        /** @description What happens to the pass, the place or the gift card that the line gave. */
        readonly AfterRefund: "keeps" | "ends";
        readonly AgentAllowed: {
            /** @description Where to send the person now. It holds a code that works once. */
            readonly address: string;
        };
        /** @description The person says yes. */
        readonly AllowAgent: {
            readonly asked: components["schemas"]["GetAccessAsked"];
            /** Format: uint16 */
            readonly days: number;
            /** @description Some of those that were asked for. */
            readonly scopes: readonly components["schemas"]["ApiScope"][];
        };
        /** @description The person's yes. */
        readonly AllowSiteSignIn: {
            readonly asked: components["schemas"]["GetSiteSignInAsked"];
        };
        readonly Answer: {
            readonly text: string;
            /** @constant */
            readonly type: "text";
        } | {
            /** @constant */
            readonly type: "yes_no";
            readonly yes: boolean;
        } | {
            /** Format: uint8 */
            readonly option: number;
            /** @constant */
            readonly type: "one_of";
        };
        /** @description Answers a request. A new answer replaces the last one, until the client has taken it. */
        readonly AnswerRequest: {
            readonly answer: components["schemas"]["RequestAnswer"];
            /**
             * @description The client reads it with the answer.
             * @default
             */
            readonly note: string;
            readonly request_id: string;
            readonly studio_id: string;
        };
        /**
         * @description By the key of the question. It may tell something about someone's health, so it is never
         *     printed, and stored only sealed.
         */
        readonly Answers: {
            readonly [key: string]: components["schemas"]["Answer"];
        };
        readonly ApiKeyMade: {
            readonly api_grant_id: string;
            /** @description Shown only now. Sent as `Authorization: Bearer ...`. */
            readonly key: string;
        };
        /**
         * @description What a person can grant to an agent.
         * @enum {string}
         */
        readonly ApiScope: "read_public" | "read_studio" | "read_people" | "read_sensitive" | "read_money" | "draft" | "edit_site" | "edit_offer" | "edit_schedule" | "edit_people" | "book_for_people" | "publish" | "send_messages" | "move_money" | "my_schedule" | "book_for_me";
        /** @description The versions of the API this instance answers, both included. */
        readonly ApiVersions: {
            /** Format: uint16 */
            readonly newest: number;
            /** Format: uint16 */
            readonly oldest: number;
        };
        /** @description Makes all the changes, or none if one of them is no longer what was looked at. */
        readonly ApplyChanges: {
            readonly change_set_id: string;
            /** @description From what was looked at. */
            readonly preview_hash: string;
        };
        readonly AppointmentOptionCreated: {
            readonly appointment_option_id: string;
        };
        readonly AppointmentOptionInfo: {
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
            /** @description What everyone pays now for the whole session. */
            readonly price?: number | null;
            readonly service_id: string;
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
        /** @description Approves the words as they are, and plans the post. */
        readonly ApprovePost: {
            readonly post_id: string;
            /** Format: uint32 */
            readonly version: number;
            /**
             * @description Leave it out to take the time that was asked for.
             * @default null
             */
            readonly when: components["schemas"]["PostWhen"] | null;
        };
        readonly ApproveWeek: {
            readonly monday: string;
            readonly person_id: string;
            readonly studio_id: string;
            /**
             * Format: uint32
             * @description So that nobody approves what they did not see.
             */
            readonly version: number;
        };
        /** @description It can no longer be booked. What is booked stays. */
        readonly ArchiveAppointmentOption: {
            readonly appointment_option_id: string;
        };
        /** @description Refused while posts for it are still planned. */
        readonly ArchiveChannel: {
            readonly channel_id: string;
        };
        /** @description Whoever has the level no longer does. */
        readonly ArchiveClientLevel: {
            readonly client_level_id: string;
        };
        /** @description It is asked no longer. What was signed stays. */
        readonly ArchiveForm: {
            readonly form_id: string;
        };
        readonly ArchiveIdea: {
            readonly idea_id: string;
        };
        /** @description Its rooms go with it. */
        readonly ArchiveLocation: {
            readonly location_id: string;
            readonly studio_id: string;
        };
        /** @description Takes it off the list. Its posts stay. */
        readonly ArchiveMarketingPlan: {
            readonly plan_id: string;
        };
        readonly ArchivePerson: {
            readonly person_id: string;
        };
        /** @description It can no longer be bought. Whoever has it keeps it. */
        readonly ArchiveProduct: {
            readonly product_id: string;
        };
        readonly ArchiveRole: {
            readonly custom_role_id: string;
        };
        readonly ArchiveRoom: {
            readonly room_id: string;
            readonly studio_id: string;
        };
        /** @description It can no longer be planned or found. What was held stays in the history. */
        readonly ArchiveService: {
            readonly service_id: string;
        };
        /** @description Nobody has it any more. */
        readonly ArchiveTag: {
            readonly tag_id: string;
        };
        readonly AskApproval: {
            readonly post_id: string;
            /** Format: uint32 */
            readonly version: number;
            /**
             * @description Leave it out to let the approver pick.
             * @default null
             */
            readonly when: components["schemas"]["PostWhen"] | null;
        };
        /** @description Before a visit of what a form is asked. */
        readonly AskedFor: {
            /** @constant */
            readonly type: "everything";
        } | {
            readonly service_ids: readonly string[];
            /** @constant */
            readonly type: "services";
        };
        /**
         * @description How someone takes part.
         * @enum {string}
         */
        readonly Attendance: "in_person" | "online";
        readonly Audience: {
            /** @constant */
            readonly type: "everyone";
        } | {
            /** @constant */
            readonly type: "new_clients";
        } | {
            readonly tag_id: string;
            /** @constant */
            readonly type: "tagged";
        };
        /**
         * @description Who an email is for. Only those of them who agreed to marketing email ever get it. A person
         *     must fit everything that is said here.
         */
        readonly Audience2: {
            /**
             * Format: uint16
             * @description Who came before, but not for so many days, and has nothing booked.
             * @default null
             */
            readonly away_for_days: number | null;
            /** @default studio */
            readonly of: components["schemas"]["AudienceOf"];
            /**
             * @description With at least one of these tags.
             * @default []
             */
            readonly tag_ids: readonly string[];
            /**
             * Format: uint16
             * @description Who came at least once in so many days.
             * @default null
             */
            readonly visited_within_days: number | null;
        };
        readonly AudienceCounts: {
            /**
             * Format: uint32
             * @description Who of them agreed to marketing email.
             */
            readonly agreed: number;
            /**
             * Format: uint32
             * @description How many emails go out now: one to each address of those who agreed.
             */
            readonly emails: number;
            /**
             * Format: uint32
             * @description Who fits.
             */
            readonly people: number;
        };
        readonly AudienceOf: "studio" | "company";
        /** @description For the app. It is shown once. */
        readonly AuthenticatorStarted: {
            /** @description To show as a QR code. */
            readonly address: string;
            /** @description To type into the app by hand. */
            readonly secret: string;
        };
        /** @description How money goes back to the client. */
        readonly BackTo: "cash" | "original" | "credit";
        /** @description What a restore would bring back. */
        readonly BackupComparison: {
            readonly tables: readonly components["schemas"]["TableThenAndNow"][];
        };
        readonly BackupInfo: {
            readonly backup_id: string;
            readonly made_at: string;
            /** Format: uint64 */
            readonly size_bytes: number;
            readonly state: components["schemas"]["BackupState"];
            readonly trial?: components["schemas"]["TrialState"] | null;
            readonly tried_at?: string | null;
        };
        readonly Backups: {
            /** @description The last try failed. The next one comes by itself. */
            readonly is_failing: boolean;
            /** @description The newest first. */
            readonly items: readonly components["schemas"]["BackupInfo"][];
        };
        readonly BackupState: ("copying" | "failed") | "checked" | "expired";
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
        readonly Board: {
            /** @description In their order. */
            readonly kinds: readonly components["schemas"]["KindInfo"][];
            /** @description In their order. */
            readonly lanes: readonly components["schemas"]["LaneInfo"][];
            /** @description Those who can have a task here. */
            readonly people: readonly components["schemas"]["TaskPerson"][];
            /** @description The open ones by their last day, then the others. */
            readonly projects: readonly components["schemas"]["ProjectInfo"][];
            /** @description In the order of their column. Closed ones begin with the newest. */
            readonly tasks: readonly components["schemas"]["TaskInfo"][];
            /** @description The day it is in the studio. */
            readonly today: string;
            /**
             * Format: uint32
             * @description Of the lanes and kinds. To send with their next change.
             */
            readonly version: number;
        };
        readonly BookableHours: {
            readonly hours: readonly components["schemas"]["OpenHours"][];
            /**
             * Format: uint32
             * @description To send when the hours are set. It differs once any of them does.
             */
            readonly hours_version: number;
            readonly rules: components["schemas"]["TimeRules"];
            /**
             * Format: uint32
             * @description To send when the rules are set.
             */
            readonly rules_version: number;
        };
        /** @description Books a free time. The session and its place are made together, or not at all. */
        readonly BookAppointment: {
            readonly appointment_option_id: string;
            /**
             * @description Where, if the option is held at the client's place. One of the client's own places.
             * @default null
             */
            readonly client_place_id: string | null;
            /**
             * @description Nothing means anyone who is free.
             * @default null
             */
            readonly instructor_id: string | null;
            /**
             * @description Without it, the best one.
             * @default null
             */
            readonly pass_id: string | null;
            /**
             * @description Someone the caller looks after. Without it, the caller.
             * @default null
             */
            readonly person_id: string | null;
            readonly starts_at: string;
            readonly studio_id: string;
        };
        /** @description The same for a client, at any time that the instructor and a room are free. */
        readonly BookAppointmentForClient: {
            readonly appointment_option_id: string;
            /**
             * @description Where, if the option is held at the client's place. One of the client's own places.
             * @default null
             */
            readonly client_place_id: string | null;
            readonly instructor_id: string;
            /**
             * @description Without it, the best one. Without any pass, they pay at the session.
             * @default null
             */
            readonly pass_id: string | null;
            /**
             * @description Leave their passes alone.
             * @default false
             */
            readonly pays_at_desk: boolean;
            readonly person_id: string;
            readonly starts_at: string;
            readonly studio_id: string;
        };
        /** @description Books a place for a client. */
        readonly BookForClient: {
            /** @default null */
            readonly attendance: components["schemas"]["Attendance"] | null;
            /**
             * @description Without it, the best one: for this course, of a membership, then the first to end. Without any pass, they pay at the desk.
             * @default null
             */
            readonly pass_id: string | null;
            /**
             * @description Leave their passes alone. They pay at the desk.
             * @default false
             */
            readonly pays_at_desk: boolean;
            readonly person_id: string;
            readonly session_id: string;
            readonly studio_id: string;
            /** @default refuse */
            readonly when_full: components["schemas"]["WhenFull"];
        };
        readonly BookingCancelled: {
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
             * @description Whoever has to pay now, or has a place kept until they do: what is for sale that gives a
             *     pass for it. Their prices are in the list of products.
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
            readonly rules: components["schemas"]["RuleSet"];
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        readonly Bookings: {
            /** @description The soonest first. */
            readonly coming: readonly components["schemas"]["Visit"][];
            /** @description The latest first, at most 50. */
            readonly past: readonly components["schemas"]["Visit"][];
        };
        readonly BookingState: ("waitlisted" | "booked" | "cancelled" | "attended" | "no_show") | "held" | "offered" | "late_cancelled";
        readonly BookOwner: {
            readonly merchant_id: string;
            readonly name: string;
        };
        /** @description Each night the books are counted a second time, from orders, passes, gift cards and credit. */
        readonly BooksCheck: {
            readonly at: string;
            /**
             * @description Where the two counts differ. Empty: all is well. It is a mistake in Openmind, and is never
             *     put right by itself.
             */
            readonly off: readonly components["schemas"]["Mismatch"][];
        };
        /** @description Books a place, or takes one that was offered. Doing it twice books it once. */
        readonly BookSession: {
            /**
             * @description Without it, in the room if there is one.
             * @default null
             */
            readonly attendance: components["schemas"]["Attendance"] | null;
            /**
             * @description Without it, the best one: for this course, of a membership, then the first to end.
             * @default null
             */
            readonly pass_id: string | null;
            /**
             * @description Someone the caller looks after. Without it, the caller.
             * @default null
             */
            readonly person_id: string | null;
            readonly session_id: string;
            /**
             * @description Wait in line if it is full.
             * @default false
             */
            readonly wait: boolean;
        };
        /** @description How the company looks. Everything may be missing: the app has its own look. */
        readonly Brand: {
            /** @description The main colour, such as `#336699`. */
            readonly color?: string | null;
        };
        /** @description How many people it went to so far. All 0 before its time. */
        readonly CampaignCounts: {
            /** Format: uint32 */
            readonly failed: number;
            /**
             * Format: uint32
             * @description The email service has taken it. Whether it arrived is not known.
             */
            readonly sent: number;
            /**
             * Format: uint32
             * @description They took their yes back before their turn came, or have no address any more.
             */
            readonly skipped: number;
            /** Format: uint32 */
            readonly waiting: number;
        };
        readonly CampaignCreated: {
            readonly campaign_id: string;
        };
        readonly CampaignInfo: {
            readonly approved_by?: string | null;
            readonly audience: components["schemas"]["Audience2"];
            readonly author_id: string;
            readonly campaign_id: string;
            /** @description By language, such as `en` or `es-US`. */
            readonly letters: {
                readonly [key: string]: components["schemas"]["CampaignLetter"];
            };
            readonly name: string;
            readonly people: components["schemas"]["CampaignCounts"];
            readonly plan_id?: string | null;
            readonly send_at?: string | null;
            readonly state: components["schemas"]["CampaignState"];
            readonly studio_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /**
         * @description The words in one language. `{name}` stands for the first name of whoever gets it. The studio's
         *     name and address and the way to stop these emails are added at the end.
         */
        readonly CampaignLetter: {
            readonly subject: string;
            readonly text: string;
        };
        readonly Campaigns: {
            /**
             * @description Whether this instance has an email service that takes marketing. Without one, emails can
             *     be written, but not sent.
             */
            readonly can_send: boolean;
            /** @description The newest first. */
            readonly items: readonly components["schemas"]["CampaignInfo"][];
        };
        readonly CampaignState: ("draft" | "sending" | "sent" | "cancelled") | "scheduled";
        /**
         * @description Cancels a booking of the caller or of someone they look after. Also leaves a waitlist, and turns
         *     down an offered place.
         */
        readonly CancelBooking: {
            readonly booking_id: string;
        };
        readonly CancelCampaign: {
            readonly campaign_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description Cancels all that is still to come of it. */
        readonly CancelCourseRun: {
            readonly course_run_id: string;
            /**
             * @description Shown to those who joined.
             * @default
             */
            readonly reason: string;
            readonly studio_id: string;
        };
        readonly CancelExperiment: {
            readonly experiment_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly CancelForClient: {
            readonly booking_id: string;
            /**
             * @description Give the visit back, however late it is.
             * @default false
             */
            readonly forgive: boolean;
            readonly studio_id: string;
        };
        readonly CancelPost: {
            readonly post_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly CancelSession: {
            /**
             * @description For staff.
             * @default
             */
            readonly reason: string;
            readonly session_id: string;
            readonly studio_id: string;
        };
        readonly CardAccount: {
            readonly connection_id: string;
            /**
             * @description With `test`, cards are only played with: nobody pays, and what they buy is given all the
             *     same.
             */
            readonly money: components["schemas"]["MoneyKind"];
            readonly state: components["schemas"]["AccountState"];
        };
        readonly CardAccounts: {
            /** @description Every merchant, also one without an account. */
            readonly items: readonly components["schemas"]["MerchantCards"][];
        };
        /** @description What a page needs to show the card form of Stripe. */
        readonly CardForm: {
            /** @description What is paid by card. Credit pays the rest of the order, once this is paid. */
            readonly by_card: number;
            /**
             * @description Opens the form. Missing while the payment is still being made, so ask again a moment later,
             *     and once there is nothing left to do.
             */
            readonly client_secret?: string | null;
            /** @description The last card was refused. The form takes another one. */
            readonly declined: boolean;
            readonly failure?: components["schemas"]["PaymentFailure"] | null;
            /** @description A bill of a membership. It is still owed when this payment comes to nothing. */
            readonly is_bill: boolean;
            /**
             * @description The card is kept, and memberships are charged to it from now on. The page must say so before
             *     it is filled in.
             */
            readonly keeps_card: boolean;
            /** @description What is paid for, so that the page can say how much before the card is filled in. */
            readonly order: components["schemas"]["OrderInfo"];
            /** @description The place that the order is for, if there is one. */
            readonly place?: components["schemas"]["PaidPlace"] | null;
            /** @description Names the studio's account to Stripe. Missing if there is none any more. */
            readonly public_key?: string | null;
            /** @description An order that is paid has succeeded, also if it cost nothing. */
            readonly state: components["schemas"]["PaymentState"];
        };
        readonly CardPayment: {
            readonly failure?: components["schemas"]["PaymentFailure"] | null;
            /** @description With `sent_back`, how far the money is on its way back. After `failed` it is tried again. */
            readonly money_back?: components["schemas"]["RefundState"] | null;
            readonly payment_id: string;
            readonly state: components["schemas"]["PaymentState"];
        };
        readonly CashCounted: {
            readonly at: string;
            /** @description Whole cents: 1999 is 19.99 */
            readonly banked: number;
            readonly by_name: string;
            readonly cash_count_id: string;
            /** @description Whole cents: 1999 is 19.99 */
            readonly counted: number;
            /** @description What should have been in it. */
            readonly expected: number;
            readonly note?: string | null;
        };
        readonly CashDrawer: {
            readonly currency: string;
            /** @description What should be in it now. */
            readonly expected: number;
            /** @description The newest first. */
            readonly items: readonly components["schemas"]["CashCounted"][];
        };
        /** @description Replaces all of it. What is booked stays as it was booked. */
        readonly ChangeAppointmentOption: {
            readonly appointment_option_id: string;
            readonly option: components["schemas"]["OptionPlan"];
            /**
             * Format: uint32
             * @description As it was read. A change by someone else meanwhile is refused, not undone.
             */
            readonly version: number;
        };
        /** @description Replaces everything but the studio. One that was approved is a draft again. */
        readonly ChangeCampaign: {
            /**
             * @default {
             *       "away_for_days": null,
             *       "of": "studio",
             *       "tag_ids": [],
             *       "visited_within_days": null
             *     }
             */
            readonly audience: components["schemas"]["Audience2"];
            readonly campaign_id: string;
            readonly letters: {
                readonly [key: string]: components["schemas"]["CampaignLetter"];
            };
            readonly name: string;
            /** @default null */
            readonly plan_id: string | null;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly ChangeChannel: {
            readonly channel_id: string;
            /** @default null */
            readonly link: string | null;
            readonly name: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description The company's name, language and look, all replaced at once. */
        readonly ChangeCompany: {
            readonly brand: components["schemas"]["Brand"];
            /** @description Used when nobody has chosen a language, such as `en` or `es-US`. */
            readonly default_language: string;
            /** @description Shown to clients on every page and message. */
            readonly name: string;
            /**
             * Format: uint32
             * @description The version that was seen before the change. A stale one is refused.
             */
            readonly version: number;
        };
        readonly ChangeCourseRun: {
            readonly course_run_id: string;
            readonly join_until: string;
            /**
             * Format: uint32
             * @description Never fewer than have joined.
             */
            readonly places: number;
            readonly single_visits: boolean;
            readonly studio_id: string;
            /**
             * Format: uint32
             * @description The one that was read.
             */
            readonly version: number;
        };
        /** @description Gives a client credit for nothing, or takes some back. */
        readonly ChangeCredit: {
            /** @description Below zero to take some back. */
            readonly amount: number;
            /** @description Why, for staff. */
            readonly note: string;
            readonly person_id: string;
            /** @description It can be spent at every studio of the same merchant. */
            readonly studio_id: string;
        };
        /**
         * @description Sales that were started keep what they had. To end a code, set `until` to now, or to its `from` if
         *     it has not begun.
         */
        readonly ChangeDiscount: {
            readonly discount_id: string;
            readonly plan: components["schemas"]["DiscountPlan"];
            /** Format: uint32 */
            readonly version: number;
        };
        readonly ChangeExperiment: {
            readonly experiment_id: string;
            readonly goal: components["schemas"]["ExperimentGoal"];
            /** Format: uint8 */
            readonly goal_days: number;
            /** @default false */
            readonly moves: boolean;
            readonly name: string;
            readonly slot: string;
            /** Format: uint32 */
            readonly version: number;
            readonly versions: readonly components["schemas"]["VersionDraft"][];
        };
        readonly ChangeFeed: {
            readonly feed_id: string;
            /** @default null */
            readonly hashtag: string | null;
            readonly layout: components["schemas"]["FeedLayout"];
            /** Format: uint8 */
            readonly most: number;
            readonly name: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description Replaces the name and the draft. What is published stays as it is until the draft is. */
        readonly ChangeForm: {
            readonly content: components["schemas"]["FormBody"];
            readonly form_id: string;
            readonly name: string;
            /**
             * Format: uint16
             * @default null
             */
            readonly valid_days: number | null;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly ChangeIdea: {
            readonly idea_id: string;
            /** @default  */
            readonly note: string;
            /** @default null */
            readonly plan_id: string | null;
            readonly title: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly ChangeLocation: {
            readonly address: components["schemas"]["Address"];
            readonly location_id: string;
            readonly name: string;
            readonly studio_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly ChangeMarketingPlan: {
            readonly first_day: string;
            /** @default null */
            readonly goal: components["schemas"]["PlanGoal"] | null;
            readonly last_day: string;
            readonly name: string;
            readonly plan_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly ChangeMedia: {
            /** @default  */
            readonly alt_text: string;
            /** @default  */
            readonly credit: string;
            readonly media_id: string;
            readonly people: components["schemas"]["PeopleShown"];
            /**
             * @description Words to find it by, without commas and up to 40 letters each. They become small letters.
             *     Send those it has as well: leaving them out takes them away.
             * @default []
             */
            readonly tags: readonly string[];
            readonly title: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly ChangePerson: {
            readonly details: components["schemas"]["PersonDetails"];
            readonly person_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description New words for a post. If they were approved before, it asks for approval again. */
        readonly ChangePost: {
            readonly body: components["schemas"]["PostBody"];
            readonly kind: components["schemas"]["PostKind"];
            /** @default null */
            readonly plan_id: string | null;
            readonly post_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly ChangePreview: {
            readonly action: string;
            /** @description How often each thing happens, by the kind of event. */
            readonly happens: {
                readonly [key: string]: number;
            };
            readonly input: {
                readonly [key: string]: unknown;
            };
            /** @description Why it cannot be made. The changes after it were not tried. */
            readonly problem?: components["schemas"]["Problem"] | null;
            /**
             * Format: int32
             * @description How many planned sessions it adds, or takes away.
             */
            readonly sessions: number;
        };
        /**
         * @description Replaces what a product is. The kind stays. Once someone has it, the terms and the level it
         *     gives stay too, and what it covers can only grow.
         */
        readonly ChangeProduct: {
            /** @default null */
            readonly client_level_id: string | null;
            readonly copy: {
                readonly [key: string]: components["schemas"]["ProductCopy"];
            };
            /** @default [] */
            readonly coverage: readonly components["schemas"]["CoverageLine"][];
            /** @default none */
            readonly digital: components["schemas"]["Digital"];
            readonly on_sale: boolean;
            readonly product_id: string;
            /** @default null */
            readonly tax_rate_id: string | null;
            readonly terms: components["schemas"]["ProductTerms"];
            /** Format: uint32 */
            readonly version: number;
        };
        readonly ChangeProject: {
            readonly plan: components["schemas"]["ProjectPlan"];
            readonly project_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description Replaces the name and the permissions. It counts at once for everyone who holds the role. */
        readonly ChangeRole: {
            readonly custom_role_id: string;
            readonly name: string;
            readonly permissions: readonly components["schemas"]["Permission"][];
            /**
             * Format: uint32
             * @description The version that was seen before the change. A stale one is refused.
             */
            readonly version: number;
        };
        readonly ChangeRoom: {
            /** Format: uint32 */
            readonly capacity: number;
            readonly name: string;
            readonly room_id: string;
            readonly studio_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly ChangesApplied: {
            /** @description The answer of each change, in order. */
            readonly answers: readonly unknown[];
        };
        /** @description Changes a series from a day on. What was before keeps its shape. */
        readonly ChangeSeries: {
            /** @description A day after today. */
            readonly from: string;
            readonly plan: components["schemas"]["Plan"];
            readonly repeats: components["schemas"]["Repeats"];
            readonly series_id: string;
            readonly studio_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /**
         * @description Replaces what is said about a service. Times that are planned already keep their length and
         *     their places.
         */
        readonly ChangeService: {
            readonly copy: {
                readonly [key: string]: components["schemas"]["ServiceCopy"];
            };
            /** Format: uint32 */
            readonly default_capacity: number;
            readonly delivery: components["schemas"]["Delivery"];
            /** Format: uint32 */
            readonly minutes: number;
            readonly service_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description Changes one time. If it belongs to a series, the series leaves alone what was changed here. */
        readonly ChangeSession: {
            readonly day: string;
            readonly plan: components["schemas"]["Plan"];
            readonly session_id: string;
            readonly studio_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly ChangeSetInfo: {
            /** @description Where a person looks at it and decides. */
            readonly address: string;
            readonly change_set_id: string;
            /** @description What each change would do now, or did. */
            readonly changes: readonly components["schemas"]["ChangePreview"][];
            /** @description What the amounts are in, such as `USD`. It is missing when the company uses several. */
            readonly currency?: string | null;
            readonly expires_at: string;
            /**
             * @description The names of the things that the changes are about, by id. What a change makes has a key
             *     such as `1.service_id`.
             */
            readonly names: {
                readonly [key: string]: string;
            };
            /** @description An agent cannot apply it. A person has to. */
            readonly needs_person: boolean;
            /** @description Who proposed it, or for whom an agent did. */
            readonly person_id: string;
            readonly person_name: string;
            /** @description To send when applying. It is missing when the changes cannot be made as they stand. */
            readonly preview_hash?: string | null;
            /** @description The program that proposed it, if one did. */
            readonly program?: string | null;
            readonly proposed_at: string;
            readonly state: components["schemas"]["ChangeSetState"];
            readonly title: string;
        };
        readonly ChangeSetLine: {
            readonly change_set_id: string;
            readonly expires_at: string;
            /** @description An agent cannot apply it. A person has to. */
            readonly needs_person: boolean;
            /** @description Who proposed it, or for whom an agent did. */
            readonly person_id: string;
            readonly person_name: string;
            /** @description The program that proposed it, if one did. */
            readonly program?: string | null;
            readonly proposed_at: string;
            readonly state: components["schemas"]["ChangeSetState"];
            readonly title: string;
        };
        readonly ChangeSets: {
            readonly items: readonly components["schemas"]["ChangeSetLine"][];
        };
        readonly ChangeSetState: ("open" | "applied" | "refused") | "expired";
        readonly ChangeShortLink: {
            readonly code: string;
            /** @description The new page. What is already printed or posted leads there too. */
            readonly target: string;
        };
        /** @description Replaces everything but the studio. */
        readonly ChangeSite: {
            readonly allows: components["schemas"]["SiteAllows"];
            readonly name: string;
            readonly origins: readonly string[];
            /** @default [] */
            readonly returns: readonly string[];
            readonly site_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description Replaces what is said about a studio. Its address on the web stays. */
        readonly ChangeStudio: {
            readonly language: string;
            readonly name: string;
            readonly studio_id: string;
            readonly style: components["schemas"]["StudioStyle"];
            readonly time_zone: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly ChangeTag: {
            readonly color: string;
            readonly name: string;
            readonly tag_id: string;
        };
        /** @description Replaces everything about a task but where it stands. */
        readonly ChangeTask: {
            readonly plan: components["schemas"]["TaskPlan"];
            readonly task_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description Adds visits to a pass, or takes some away. */
        readonly ChangeVisits: {
            /**
             * Format: int16
             * @description How many more. Below zero takes away.
             */
            readonly more: number;
            readonly pass_id: string;
        };
        readonly ChannelCreated: {
            readonly channel_id: string;
        };
        /** @description A page or profile at a network. */
        readonly ChannelInfo: {
            readonly channel_id: string;
            /** @description Its public page. */
            readonly link?: string | null;
            readonly name: string;
            readonly network: components["schemas"]["Network"];
            readonly posting_times: readonly components["schemas"]["PostingTime"][];
            /** @description Missing when it speaks for the whole company. */
            readonly studio_id?: string | null;
            /** @description The clock of its posting times. */
            readonly time_zone: string;
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        readonly Channels: {
            readonly items: readonly components["schemas"]["ChannelInfo"][];
        };
        /** @description Asks what became of the payment. A page sends it when the card form says that it is done. */
        readonly CheckCheckout: {
            readonly order_id: string;
        };
        /** @description What of the books is counted a second time each night. */
        readonly CheckedPart: "entries" | "receivable" | "deferred_revenue" | "gift_card_liability" | "client_credit";
        /** @description Someone came. */
        readonly CheckIn: {
            readonly booking_id: string;
            readonly studio_id: string;
        };
        /** @description Asks which cards of the caller Stripe keeps. A page sends it when the form says that it is done. */
        readonly CheckMyCards: {
            readonly studio_id: string;
        };
        readonly Checkout: {
            readonly order: components["schemas"]["OrderInfo"];
            /** @description Nothing for an order without a rest to pay by card. It is paid at once. */
            readonly payment?: components["schemas"]["CardPayment"] | null;
            /** @description The place that the order is for, if there is one. */
            readonly place?: components["schemas"]["PaidPlace"] | null;
        };
        readonly ChosenVersion: {
            readonly content: components["schemas"]["VersionContent"];
            readonly experiment_id: string;
            /** @description Whether to say when it was seen. */
            readonly is_counted: boolean;
            readonly name: string;
            readonly version_id: string;
        };
        readonly ClassGiven: {
            readonly day: string;
            /** Format: uint32 */
            readonly minutes: number;
            /** @description In the company's own language. */
            readonly name: string;
            /** @description On the clock of the studio, such as "09:30". */
            readonly time: string;
        };
        /**
         * @description The program a person signed in with.
         * @enum {string}
         */
        readonly Client: "web" | "ios" | "android";
        readonly ClientForms: {
            readonly missing: readonly components["schemas"]["MissingForm"][];
            /** @description The newest first. */
            readonly signed: readonly components["schemas"]["SignedForm"][];
        };
        readonly ClientLevelCreated: {
            readonly client_level_id: string;
        };
        readonly ClientLevelGiven: {
            readonly person_level_id: string;
        };
        readonly ClientLevelInfo: {
            readonly client_level_id: string;
            readonly name: string;
        };
        readonly ClientLevels: {
            /** @description The lowest first. */
            readonly items: readonly components["schemas"]["ClientLevelInfo"][];
        };
        /** @description Without the address, which only the staff of a session there see. */
        readonly ClientPlaceInfo: {
            readonly client_place_id: string;
            readonly label: string;
            /** Format: uint16 */
            readonly travel_minutes: number;
        };
        readonly ClientPlaces: {
            readonly items: readonly components["schemas"]["ClientPlaceInfo"][];
        };
        /** @description Send the parts in any order, each to the address for parts. Then say that the clip is whole. */
        readonly ClipStarted: {
            /**
             * Format: uint32
             * @description Every part but the last is this long.
             */
            readonly part_bytes: number;
            /** Format: uint32 */
            readonly parts: number;
            readonly upload_id: string;
        };
        readonly ClosedTasks: {
            readonly items: readonly components["schemas"]["TaskInfo"][];
            /** @description To ask for the next page with. Missing on the last one. */
            readonly next?: string | null;
        };
        /** @description Closes the books up to a day. Nothing can be written there afterwards, and it cannot be undone. */
        readonly CloseMonth: {
            /**
             * @description Whose books. It may be left out when the company has only one merchant.
             * @default null
             */
            readonly merchant_id: string | null;
            /** @description The last day of a month that is over, such as `2026-11-30`. */
            readonly through: string;
        };
        /** @description Hides a studio for good, or until it is opened again. */
        readonly CloseStudio: {
            readonly studio_id: string;
        };
        /** @description Off the whole sale, before tax that is added. Of a membership only the first payment is cheaper. */
        readonly CodeOff: {
            /** Format: uint16 */
            readonly bps: number;
            /** @constant */
            readonly type: "percent";
        } | {
            /** @description Whole cents: 1999 is 19.99 */
            readonly amount: number;
            /** @constant */
            readonly type: "amount";
        };
        /** @description Of paid sales, in the studios where the caller does marketing. */
        readonly CodeResult: {
            /** @description Three letters, such as `USD`. Both amounts are in it. */
            readonly currency: string;
            readonly discount_id: string;
            /** @description What the code took off. */
            readonly given: number;
            /**
             * @description What came in and stayed, without tax and tips. What went back as credit stayed. What was paid
             *     from a gift card or with credit came in before, so it does not count again.
             */
            readonly income: number;
            /**
             * Format: uint32
             * @description Of these, how many were the first thing that a client bought.
             */
            readonly new_clients: number;
            /**
             * Format: uint32
             * @description Without those that were given back in full.
             */
            readonly sales: number;
        };
        readonly CodeResults: {
            /** @description Of the codes that were used. */
            readonly items: readonly components["schemas"]["CodeResult"][];
        };
        /** @description The same for every address, whether somebody has it or not. */
        readonly CodeSent: {
            /** @description To send back with the code. */
            readonly challenge_id: string;
            /** Format: uint8 */
            readonly minutes: number;
        };
        readonly CommentOnTask: {
            readonly task_id: string;
            readonly text: string;
        };
        readonly CompanyChanged: {
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        /** @description What the company says about itself, for whoever may change it. */
        readonly CompanyInfo: {
            readonly brand: components["schemas"]["Brand"];
            readonly default_language: string;
            /** @description Who takes the money: one, or one for each owner in a franchise. */
            readonly merchants: readonly components["schemas"]["MerchantInfo"][];
            readonly name: string;
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        readonly ConfirmAuthenticator: {
            /** @description The six digits the app shows now, as proof that it works. */
            readonly code: string;
        };
        /** @description Connects an account, or brings new keys for the one that is there. */
        readonly ConnectCardAccount: {
            readonly merchant_id: string;
            /** @description The publishable key of the same account, which begins with `pk_`. */
            readonly public_key: string;
            /** @description A restricted key, which begins with `rk_`. */
            readonly secret_key: string;
        };
        readonly Consents: {
            readonly at?: string | null;
            /** @description Missing when nobody ever said anything. */
            readonly evidence?: components["schemas"]["Evidence"] | null;
            readonly marketing_email: components["schemas"]["ConsentState"];
        };
        readonly ConsentState: ("granted" | "refused") | "unknown";
        readonly Contact: {
            readonly address: components["schemas"]["ContactAddress"];
            readonly contact_point_id: string;
            /** @description The one that messages go to. */
            readonly main: boolean;
            /** @description They sign in with it. */
            readonly signs_in: boolean;
        };
        readonly ContactAdded: {
            readonly contact_point_id: string;
        };
        readonly ContactAddress: {
            readonly email: string;
            /** @constant */
            readonly type: "email";
        } | {
            readonly phone: string;
            /** @constant */
            readonly type: "phone";
        };
        /**
         * @description Says what is in the drawer of a studio. The books follow it, and a difference is a cost, or takes
         *     one away.
         */
        readonly CountCash: {
            /**
             * @description What was then taken out for the bank.
             * @default 0
             */
            readonly banked: number;
            /** @description All the money that was in it. */
            readonly counted: number;
            /**
             * @description What should have been in it when it was counted, as `get_cash_drawer` said. If something was
             *     sold since, the count is refused.
             */
            readonly expected: number;
            /** @default null */
            readonly note: string | null;
            readonly studio_id: string;
        };
        /** @description How a network counts the length of a text. */
        readonly Counting: ("characters" | "bytes") | "utf16" | "emoji_as_bytes";
        readonly CoursePeople: {
            /** @description By family name. Also those who left, or whose course was cancelled. */
            readonly items: readonly components["schemas"]["CoursePerson"][];
        };
        readonly CoursePerson: {
            readonly family_name: string;
            readonly given_name: string;
            /** @description They left, or the course was cancelled. */
            readonly left: boolean;
            /** @description What they joined with, for a refund. */
            readonly order_id?: string | null;
            readonly pass_id?: string | null;
            readonly person_id: string;
        };
        readonly CourseRunCreated: {
            /** @description To be named in the terms of the product that sells it. */
            readonly course_run_id: string;
        };
        readonly CourseRunInfo: {
            readonly course_run_id: string;
            readonly join_until: string;
            /**
             * Format: uint32
             * @description How many have joined.
             */
            readonly joined: number;
            /** Format: uint32 */
            readonly places: number;
            readonly service_id: string;
            readonly sessions: readonly components["schemas"]["CourseSession"][];
            readonly single_visits: boolean;
            readonly state: components["schemas"]["RunState"];
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        readonly CourseRuns: {
            /** @description At most 200. */
            readonly items: readonly components["schemas"]["CourseRunInfo"][];
        };
        readonly Courses: {
            readonly items: readonly components["schemas"]["PublicCourse"][];
            /** @description The studio's clock, which `day` and `time` are of. */
            readonly time_zone: string;
        };
        readonly CourseSession: {
            readonly session_id: string;
            readonly state: components["schemas"]["SessionState"];
            readonly when: components["schemas"]["When"];
        };
        readonly CourseSessionAdded: {
            /**
             * Format: uint32
             * @description How many of those who joined the course have a place in it.
             */
            readonly booked: number;
            /** @description Those who have something else at that time, or whose pass is over. */
            readonly not_booked: readonly string[];
            readonly session_id: string;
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
            readonly appointment_option_id: string | null;
            /**
             * @description Also the videos of these services.
             * @default false
             */
            readonly includes_video: boolean;
            /** @default null */
            readonly service_id: string | null;
            /**
             * @description Services with this tag.
             * @default null
             */
            readonly service_tag_id: string | null;
            /** @default null */
            readonly studio_id: string | null;
        };
        readonly CreateApiKey: {
            /** Format: uint16 */
            readonly days: number;
            readonly name: string;
            readonly scopes: readonly components["schemas"]["ApiScope"][];
        };
        readonly CreateAppointmentOption: {
            readonly option: components["schemas"]["OptionPlan"];
        };
        readonly CreateCampaign: {
            /**
             * @default {
             *       "away_for_days": null,
             *       "of": "studio",
             *       "tag_ids": [],
             *       "visited_within_days": null
             *     }
             */
            readonly audience: components["schemas"]["Audience2"];
            /** @description By language. That of the company is needed. */
            readonly letters: {
                readonly [key: string]: components["schemas"]["CampaignLetter"];
            };
            /** @description Only staff see it. */
            readonly name: string;
            /** @default null */
            readonly plan_id: string | null;
            /** @description The studio it speaks for. */
            readonly studio_id: string;
        };
        readonly CreateChannel: {
            /**
             * @description Its public page, beginning with `https://`.
             * @default null
             */
            readonly link: string | null;
            readonly name: string;
            readonly network: components["schemas"]["Network"];
            /**
             * @description Leave it out when the channel speaks for the whole company.
             * @default null
             */
            readonly studio_id: string | null;
        };
        /** @description Adds a level above all the others. */
        readonly CreateClientLevel: {
            readonly name: string;
        };
        /** @description Plans a course with all of its days. */
        readonly CreateCourseRun: {
            /** @description Such as `2027-01-05`, each once, at most 60. */
            readonly days: readonly string[];
            /**
             * @description Only staff see it until it is opened.
             * @default false
             */
            readonly draft: boolean;
            /**
             * @description From then on nobody joins any more. Without it, until the first session begins. Whoever
             *     joins later has the sessions that are left.
             * @default null
             */
            readonly join_until: string | null;
            /**
             * Format: uint32
             * @description How many people can join. Never more than have a place in each session.
             */
            readonly places: number;
            /** @description How each of them is held. A single one can be changed later. */
            readonly plan: components["schemas"]["Plan"];
            /** @description A course or a workshop. */
            readonly service_id: string;
            /**
             * @description Whether a single session can be booked as well.
             * @default false
             */
            readonly single_visits: boolean;
            readonly studio_id: string;
        };
        readonly CreateDiscount: {
            /**
             * @description Whose sales. It may be left out when the company has only one merchant.
             * @default null
             */
            readonly merchant_id: string | null;
            readonly plan: components["schemas"]["DiscountPlan"];
        };
        readonly CreateExperiment: {
            readonly goal: components["schemas"]["ExperimentGoal"];
            /**
             * Format: uint8
             * @description How long after seeing it the goal still counts.
             */
            readonly goal_days: number;
            /**
             * @description Whether more visitors see the better version, day by day. Each keeps at least 10%. Without
             *     it the shares stay, and the answer comes sooner.
             * @default false
             */
            readonly moves: boolean;
            readonly name: string;
            /** @description The name of the tested part of the site, such as `home-heading`. Small letters and dashes. */
            readonly slot: string;
            /** @description Two to four. */
            readonly versions: readonly components["schemas"]["VersionDraft"][];
        };
        readonly CreateFeed: {
            readonly channel_id: string;
            /**
             * @description Only posts with this hashtag.
             * @default null
             */
            readonly hashtag: string | null;
            readonly layout: components["schemas"]["FeedLayout"];
            /**
             * Format: uint8
             * @description How many posts it shows, the newest first.
             */
            readonly most: number;
            /** @description For staff. Visitors do not see it. */
            readonly name: string;
        };
        /** @description Makes a form, not yet published and asked of nobody. */
        readonly CreateForm: {
            readonly content: components["schemas"]["FormBody"];
            readonly kind: components["schemas"]["FormKind"];
            /** @description What staff call it. */
            readonly name: string;
            /**
             * Format: uint16
             * @description After so many days it has to be filled in again. Without it, never.
             * @default null
             */
            readonly valid_days: number | null;
        };
        readonly CreateIdea: {
            /** @default  */
            readonly note: string;
            /** @default null */
            readonly plan_id: string | null;
            readonly title: string;
        };
        readonly CreateLocation: {
            readonly address: components["schemas"]["Address"];
            readonly name: string;
            readonly studio_id: string;
        };
        /** @description Something to promote, with a goal and dates. Posts can belong to it. */
        readonly CreateMarketingPlan: {
            /** @description Such as `2027-01-04`. */
            readonly first_day: string;
            /** @default null */
            readonly goal: components["schemas"]["PlanGoal"] | null;
            readonly last_day: string;
            readonly name: string;
        };
        /** @description Adds someone. Look first whether they are here already. */
        readonly CreatePerson: {
            readonly details: components["schemas"]["PersonDetails"];
            /** @default null */
            readonly email: string | null;
            /** @default null */
            readonly phone: string | null;
        };
        /** @description Writes the same post for several channels. Each can then be changed on its own. */
        readonly CreatePosts: {
            readonly body: components["schemas"]["PostBody"];
            readonly channel_ids: readonly string[];
            /** @default null */
            readonly idea_id: string | null;
            readonly kind: components["schemas"]["PostKind"];
            /** @default null */
            readonly plan_id: string | null;
        };
        readonly CreateProduct: {
            /**
             * @description Only for a membership: the level it gives.
             * @default null
             */
            readonly client_level_id: string | null;
            /** @description By language. It must have the company's own. */
            readonly copy: {
                readonly [key: string]: components["schemas"]["ProductCopy"];
            };
            /**
             * @description Only for visits, packs and memberships, which need at least one line.
             * @default []
             */
            readonly coverage: readonly components["schemas"]["CoverageLine"][];
            /** @default none */
            readonly digital: components["schemas"]["Digital"];
            /**
             * @description Who sells it. It may be left out when the company has only one merchant.
             * @default null
             */
            readonly merchant_id: string | null;
            /** @description Whether clients can buy it at once. Never for a fee. */
            readonly on_sale: boolean;
            /**
             * @description What everyone pays from now on. A gift card has none.
             * @default null
             */
            readonly price: number | null;
            /**
             * @description Nothing means that no tax is due.
             * @default null
             */
            readonly tax_rate_id: string | null;
            readonly terms: components["schemas"]["ProductTerms"];
        };
        readonly CreateProject: {
            readonly plan: components["schemas"]["ProjectPlan"];
            readonly studio_id: string;
        };
        /** @description Makes a role that the company puts together itself, such as "Weekend desk". */
        readonly CreateRole: {
            readonly name: string;
            readonly permissions: readonly components["schemas"]["Permission"][];
        };
        readonly CreateRoom: {
            /**
             * Format: uint32
             * @description How many people fit.
             */
            readonly capacity: number;
            readonly location_id: string;
            readonly name: string;
            readonly studio_id: string;
        };
        /** @description Plans something for certain days of the week, from a day on. */
        readonly CreateSeries: {
            readonly from: string;
            readonly plan: components["schemas"]["Plan"];
            readonly repeats: components["schemas"]["Repeats"];
            readonly service_id: string;
            readonly studio_id: string;
        };
        readonly CreateService: {
            /** @description By language. It must have the company's own. */
            readonly copy: {
                readonly [key: string]: components["schemas"]["ServiceCopy"];
            };
            /**
             * Format: uint32
             * @description How many people can join, unless a time says otherwise.
             */
            readonly default_capacity: number;
            readonly delivery: components["schemas"]["Delivery"];
            readonly kind: components["schemas"]["ServiceKind"];
            /**
             * Format: uint32
             * @description How long it takes.
             */
            readonly minutes: number;
        };
        /** @description Plans one time. */
        readonly CreateSession: {
            readonly day: string;
            /**
             * @description Only staff see it until it is opened.
             * @default false
             */
            readonly draft: boolean;
            readonly plan: components["schemas"]["Plan"];
            readonly service_id: string;
            readonly studio_id: string;
        };
        readonly CreateShortLink: {
            /**
             * @description A discount code to bring along, as `discount` in the address. The page of prices fills it in.
             * @default null
             */
            readonly discount_id: string | null;
            /** @description What kind of place that is, such as `social`, `email` or `print`. */
            readonly medium: string;
            /** @default null */
            readonly plan_id: string | null;
            /** @description Where it will stand, such as `instagram` or `door-poster`. Small letters and dashes. */
            readonly source: string;
            /** @description The page it leads to, beginning with `https://`. */
            readonly target: string;
        };
        readonly CreateSite: {
            readonly allows: components["schemas"]["SiteAllows"];
            readonly name: string;
            /**
             * @description Where its pages are, each a whole `https` address without a path, such as
             *     `https://www.example.com`. No address that many people share, and none that another website
             *     here has. `www.` and the name without it are two.
             */
            readonly origins: readonly string[];
            /**
             * @description Whole addresses that our pages may send someone back to. They give no power to call us.
             * @default []
             */
            readonly returns: readonly string[];
            /**
             * @description `None`: for the whole company.
             * @default null
             */
            readonly studio_id: string | null;
        };
        /** @description Adds a studio. Only staff see it until it is opened. */
        readonly CreateStudio: {
            readonly language: string;
            readonly name: string;
            readonly style: components["schemas"]["StudioStyle"];
            readonly time_zone: string;
        };
        readonly CreateTag: {
            readonly color: string;
            readonly name: string;
        };
        /** @description It comes last in its column. */
        readonly CreateTask: {
            readonly plan: components["schemas"]["TaskPlan"];
            readonly state: components["schemas"]["TaskState"];
            readonly studio_id: string;
        };
        readonly CreditInfo: {
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            /** @description Whole cents: 1999 is 19.99 */
            readonly left: number;
            readonly merchant_id: string;
            readonly merchant_name: string;
            /** @description The last 50, the newest first. */
            readonly moves: readonly components["schemas"]["CreditMoveInfo"][];
            /** @description The studios where it can be spent. */
            readonly studio_ids: readonly string[];
            /** @description The clock of the merchant, such as `America/New_York`. */
            readonly time_zone: string;
        };
        readonly CreditMoveInfo: {
            /** @description Below zero when it was spent or taken back. */
            readonly amount: number;
            readonly at: string;
            /** @description What staff wrote, for staff only. */
            readonly note?: string | null;
            readonly reason: components["schemas"]["CreditReason"];
        };
        /** @description Why the credit of a client changed. */
        readonly CreditReason: ("spent" | "refund" | "gift_card" | "import") | "given";
        /** @description One for each merchant where they ever had some. Credit of one cannot be spent at another. */
        readonly Credits: {
            readonly items: readonly components["schemas"]["CreditInfo"][];
        };
        readonly CustomAmount: {
            /** @description Whole cents: 1999 is 19.99 */
            readonly least: number;
            /** @description Whole cents: 1999 is 19.99 */
            readonly most: number;
        };
        readonly CustomRoleInfo: {
            readonly custom_role_id: string;
            readonly name: string;
            readonly permissions: readonly components["schemas"]["Permission"][];
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        /** @enum {string} */
        readonly Day: "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday";
        readonly DecideExperiment: {
            readonly experiment_id: string;
            /** Format: uint32 */
            readonly version: number;
            /** @description From now on everyone sees this one. */
            readonly winner_id: string;
        };
        /** @description Where people take part. */
        readonly Delivery: ("in_person" | "online_one_to_one" | "online_group") | "hybrid";
        /** @description What is paid when it is booked. Whoever cancels in time gets it back. */
        readonly Deposit: {
            /** @description If the session costs less, that is all there is to pay. */
            readonly amount: number;
            readonly kept: components["schemas"]["DepositKept"];
        };
        /** @description What happens to a deposit when the client cancels late or does not come. */
        readonly DepositKept: "late_or_no_show" | "never";
        readonly DeskPayment: {
            /** @description Whole cents: 1999 is 19.99 */
            readonly amount: number;
            readonly with: components["schemas"]["DeskTender"];
        };
        /** @description Money that is there at once, and that no provider brings. */
        readonly DeskTender: ("cash" | "check") | "external" | "credit";
        /**
         * @description What of it is not in the room. The app stores have rules of their own for that.
         * @enum {string}
         */
        readonly Digital: "none" | "one_to_one" | "group" | "recorded" | "mixed";
        readonly DisconnectCardAccount: {
            readonly connection_id: string;
            /**
             * @description For a key that will never work again. Payments under way count as not made then, and refunds
             *     that Stripe did not confirm as not sent. Whether it was so shows only at Stripe.
             * @default false
             */
            readonly even_if_open: boolean;
        };
        readonly DiscountCreated: {
            readonly discount_id: string;
        };
        readonly DiscountInfo: {
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            readonly discount_id: string;
            readonly merchant_id: string;
            readonly plan: components["schemas"]["DiscountPlan"];
            /**
             * Format: uint32
             * @description By sales that are paid, or that somebody is paying now.
             */
            readonly used: number;
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        /** @description What a code does, and when. */
        readonly DiscountPlan: {
            /** @description Letters, digits and dashes, with at least one letter. Small and large letters are the same. */
            readonly code: string;
            /**
             * @description Nothing means from now on.
             * @default null
             */
            readonly from: string | null;
            /**
             * Format: uint32
             * @description How many sales of one client it works for.
             * @default null
             */
            readonly most_each: number | null;
            /**
             * Format: uint32
             * @description How many sales it works for.
             * @default null
             */
            readonly most_uses: number | null;
            readonly off: components["schemas"]["CodeOff"];
            /**
             * @description The first moment it no longer works.
             * @default null
             */
            readonly until: string | null;
        };
        readonly Discounts: {
            readonly items: readonly components["schemas"]["DiscountInfo"][];
        };
        /** @description Nothing more to say. */
        readonly Done: Record<string, never>;
        /** @description Gives up a sale that was not paid. */
        readonly DropSale: {
            readonly order_id: string;
        };
        readonly EndClientLevel: {
            readonly person_level_id: string;
        };
        readonly EndGrant: {
            readonly api_grant_id: string;
        };
        /** @description Ends a membership. */
        readonly EndMembership: {
            readonly membership_id: string;
            readonly when: components["schemas"]["LeaveWhen"];
        };
        /** @description Leaves, as agreed: after what is paid for and after the months the member agreed to stay. */
        readonly EndMyMembership: {
            readonly membership_id: string;
        };
        /** @description Signs the person who asks out on one website. */
        readonly EndMySiteSession: {
            readonly site_session_id: string;
        };
        /** @description Takes a pass away for good, without paying anything back. */
        readonly EndPass: {
            readonly pass_id: string;
        };
        /** @description Ends a price now, or never lets it begin. */
        readonly EndPrice: {
            readonly price_id: string;
        };
        /** @description Takes what comes after a day out of the schedule. */
        readonly EndSeries: {
            /** @description The last day it can be held. Today or later. */
            readonly last_day: string;
            readonly series_id: string;
            readonly studio_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description Signs another browser or phone out. */
        readonly EndSession: {
            readonly session_id: string;
        };
        /** @description Signs the visitor out on this website. */
        readonly EndSiteSession: Record<string, never>;
        /** @description Ends a standing time. What was booked after the last day is cancelled at no cost. */
        readonly EndStandingTime: {
            /** @description Today at the earliest. */
            readonly last_day: string;
            readonly standing_id: string;
            readonly studio_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /**
         * @description Its last day, today or later. Products that name it are sold without tax afterwards, until they
         *     name another. The day before it begins takes back one that has not begun.
         */
        readonly EndTaxRate: {
            readonly tax_rate_id: string;
            readonly until: string;
        };
        /** @description How we know. */
        readonly Evidence: ("sign_up" | "import") | "settings" | "unsubscribe_link" | "staff" | "provider_complaint";
        readonly ExperimentCreated: {
            readonly experiment_id: string;
        };
        /** @description What a visitor should do. The page says when it happened. */
        readonly ExperimentGoal: "schedule_seen" | "clicked";
        readonly ExperimentInfo: {
            readonly ended_at?: string | null;
            readonly experiment_id: string;
            readonly goal: components["schemas"]["ExperimentGoal"];
            /** Format: uint8 */
            readonly goal_days: number;
            /** @description Whether the shares move to the better version each day. */
            readonly moves: boolean;
            readonly name: string;
            readonly slot: string;
            readonly started_at?: string | null;
            readonly state: components["schemas"]["ExperimentState"];
            /** @description Missing before the first start. */
            readonly verdict?: components["schemas"]["ExperimentVerdict"] | null;
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
            readonly versions: readonly components["schemas"]["VersionInfo"][];
            readonly winner_id?: string | null;
        };
        readonly ExperimentOutlook: {
            /**
             * Format: uint32
             * @description Missing when a number is, or when it would never show.
             */
            readonly days?: number | null;
            /** @description Whether an earlier test of the same part filled in one of them. */
            readonly is_from_earlier: boolean;
            /** @description Whether it ends within three months. Longer than that it is not worth it. */
            readonly is_worth_it: boolean;
            /**
             * Format: uint16
             * @description The smallest change of the rate that would be found, as a part of it.
             */
            readonly lift_bps: number;
            /** Format: uint16 */
            readonly rate_bps?: number | null;
            /**
             * Format: uint32
             * @description What it was worked out with. Missing when nobody said it and no earlier test knows.
             */
            readonly visitors_a_week?: number | null;
        };
        readonly Experiments: {
            readonly items: readonly components["schemas"]["ExperimentInfo"][];
        };
        /** @enum {string} */
        readonly ExperimentState: "draft" | "running" | "paused" | "decided" | "cancelled";
        /** @description What the counts say so far. */
        readonly ExperimentVerdict: {
            /** Format: uint16 */
            readonly more_days_needed: number;
            /**
             * Format: uint32
             * @description Over all versions together.
             */
            readonly more_visitors_needed: number;
            /** @constant */
            readonly says: "too_early";
        } | {
            readonly chances: readonly components["schemas"]["VersionChance"][];
            /** @constant */
            readonly says: "leaning";
        } | {
            readonly chance: components["schemas"]["VersionChance"];
            /** @constant */
            readonly says: "winner";
        } | {
            /** @constant */
            readonly says: "no_real_difference";
        };
        readonly Family: {
            /** @description Whether the caller may book and pay for them stands with each. */
            readonly items: readonly components["schemas"]["Guardianship"][];
        };
        /** @description A post that the feed shows, or would show if it were not hidden. */
        readonly FeedChoice: {
            readonly hidden: boolean;
            /** @description The picture, as staff load it: that of a hidden post is not public. */
            readonly medium: components["schemas"]["MediaInfo"];
            readonly post: components["schemas"]["FeedPost"];
        };
        readonly FeedChoices: {
            readonly items: readonly components["schemas"]["FeedChoice"][];
        };
        readonly FeedCreated: {
            readonly feed_id: string;
        };
        readonly FeedInfo: {
            readonly channel_id: string;
            readonly feed_id: string;
            /** @description Without the sign. */
            readonly hashtag?: string | null;
            readonly layout: components["schemas"]["FeedLayout"];
            /** Format: uint8 */
            readonly most: number;
            readonly name: string;
            /** Format: uint32 */
            readonly version: number;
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
        readonly Feeds: {
            readonly items: readonly components["schemas"]["FeedInfo"][];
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
        readonly FieldCode: ("missing" | "too_short" | "too_long" | "wrong_form") | "well_known" | "taken" | "shared_address";
        readonly FieldProblem: {
            readonly code: components["schemas"]["FieldCode"];
            readonly field: string;
        };
        /** @description A form as it was signed. */
        readonly FilledForm: {
            /** @description `None` if nothing was asked, if it was on paper, or if they are kept no longer. */
            readonly answers?: components["schemas"]["Answers"] | null;
            /** @description Someone who looks after them signed. */
            readonly by_guardian: boolean;
            readonly content: components["schemas"]["FormBody"];
            /** @description Questions that were answered, but whoever asks may not see how. */
            readonly hidden: readonly string[];
            readonly kind: components["schemas"]["FormKind"];
            readonly on_paper: boolean;
            readonly signed_at: string;
            readonly signed_name?: string | null;
        };
        readonly FinishEmailSignIn: {
            readonly challenge_id: string;
            readonly client: components["schemas"]["Client"];
            /** @description The eight digits of the email. Spaces do not matter. */
            readonly code: string;
        };
        readonly FinishOutsideSignIn: {
            readonly browser_secret: string;
            readonly challenge_id: string;
            readonly client: components["schemas"]["Client"];
            /** @description What the service gave the person to bring back. */
            readonly code: string;
        };
        readonly FinishPasskey: {
            readonly authenticator_data: string;
            readonly challenge_id: string;
            readonly client_data: string;
            /** @description What to call it, such as the name of the phone. */
            readonly label: string;
            /** @description What `getPublicKey()` gives. Nothing if the browser does not know this kind of key. */
            readonly public_key?: string | null;
        };
        readonly FinishPasskeySignIn: {
            readonly challenge_id: string;
            readonly client: components["schemas"]["Client"];
            readonly passkey: components["schemas"]["PasskeyProof"];
        };
        readonly FinishSecondStep: {
            readonly challenge_id: string;
            readonly client: components["schemas"]["Client"];
            readonly proof: components["schemas"]["SecondProof"];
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
        /** @description Lets a late cancel or a no-show pass, and gives the visit back. */
        readonly ForgiveBooking: {
            readonly booking_id: string;
            readonly studio_id: string;
        };
        /** @description A form in all its languages, as it was put before people. */
        readonly FormBody: {
            /** @description By language. It must have the company's own. */
            readonly copy: {
                readonly [key: string]: components["schemas"]["FormCopy"];
            };
            /** @default [] */
            readonly questions: readonly components["schemas"]["Question"][];
        };
        readonly FormCopy: {
            /**
             * @description What is agreed to, or why it is asked.
             * @default
             */
            readonly text: string;
            readonly title: string;
        };
        readonly FormCreated: {
            readonly form_id: string;
        };
        readonly FormEdition: {
            readonly content: components["schemas"]["FormBody"];
            /** Format: uint32 */
            readonly edition: number;
            /** Format: uint16 */
            readonly valid_days?: number | null;
        };
        readonly FormInfo: {
            readonly asked_for: components["schemas"]["AskedFor"];
            /** @description Newer than what is published. */
            readonly draft?: components["schemas"]["FormEdition"] | null;
            readonly form_id: string;
            readonly kind: components["schemas"]["FormKind"];
            readonly name: string;
            readonly published?: components["schemas"]["FormEdition"] | null;
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        readonly FormKind: "waiver" | "intake";
        readonly Forms: {
            readonly items: readonly components["schemas"]["FormInfo"][];
        };
        readonly FormSigned: {
            readonly form_answer_id: string;
        };
        readonly FormToSign: {
            /** @description The start of the first visit it is asked for. */
            readonly before: string;
            readonly content: components["schemas"]["FormBody"];
            /** Format: uint32 */
            readonly edition: number;
            readonly form_id: string;
            readonly kind: components["schemas"]["FormKind"];
        };
        /** @description What can be bought today, as a website shows it. */
        readonly ForSale: {
            readonly items: readonly components["schemas"]["Offer"][];
        };
        /** @description The shape that a network shows pictures and videos in. Widths are for a height of 100. */
        readonly Frame: {
            /** Format: uint16 */
            readonly narrowest: number;
            /** @constant */
            readonly type: "feed";
            /**
             * Format: uint16
             * @description `None`: however wide it is.
             */
            readonly widest?: number | null;
        } | {
            /** @constant */
            readonly type: "screen";
            /** Format: uint16 */
            readonly width: number;
        } | {
            /** @constant */
            readonly type: "player";
            /** Format: uint16 */
            readonly width: number;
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
        /** @description Stops a membership for some days. The paid days it takes are given back after it. */
        readonly FreezeMembership: {
            /** @description Today, or a later day that is paid for already. */
            readonly from: string;
            readonly membership_id: string;
            /** @description The first day it goes on. */
            readonly until: string;
        };
        /** @description The same, by the member. */
        readonly FreezeMyMembership: {
            readonly from: string;
            readonly membership_id: string;
            readonly until: string;
        };
        /** @description Nobody can use it for now. What is booked already stays. */
        readonly FreezePass: {
            readonly pass_id: string;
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
        /** @description What a program sent the person here with, as it stands in the address (OAuth 2.1). */
        readonly GetAccessAsked: {
            readonly client_id: string;
            readonly code_challenge?: string | null;
            readonly code_challenge_method?: string | null;
            readonly redirect_uri: string;
            readonly resource?: string | null;
            readonly response_type?: string | null;
            readonly scope?: string | null;
            readonly state?: string | null;
        };
        /** @description What the website put into the address of our page. */
        readonly GetSiteSignInAsked: {
            readonly code_challenge: string;
            /** @description `S256` */
            readonly code_challenge_method: string;
            /** @description The page to go back to, at one of the addresses of the website. */
            readonly return_to: string;
            readonly site_id: string;
            /**
             * @description Given back as it is.
             * @default null
             */
            readonly state: string | null;
        };
        readonly GiftCardCode: {
            /** @description Such as `ABCD-EFGH-IJKL-MNOP`. Whoever has it can use the card. */
            readonly code: string;
        };
        /** @description One that was bought. Its code is asked for by itself, because it is as good as money. */
        readonly GiftCardInfo: {
            readonly gift_card_id: string;
            readonly last_day?: string | null;
            readonly state: components["schemas"]["GiftCardState"];
        };
        readonly GiftCardState: "active" | "used" | "void" | "expired";
        readonly GiftCardUsed: {
            /** @description Whole cents: 1999 is 19.99 */
            readonly amount: number;
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            /** @description Where the credit can be spent. */
            readonly merchant_id: string;
        };
        /** @description Opens a week again that was sent or approved. */
        readonly GiveBackWeek: {
            readonly because: string;
            readonly monday: string;
            readonly person_id: string;
            readonly studio_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description Gives a client a level by hand. It takes the place of the same level given before. */
        readonly GiveClientLevel: {
            readonly client_level_id: string;
            /**
             * @description The last day it counts, such as `2027-06-30`. Without one, it counts until someone ends it.
             * @default null
             */
            readonly last_day: string | null;
            readonly person_id: string;
        };
        readonly GivenRole: {
            readonly held: components["schemas"]["HeldRole"];
            /** @description To take the role away again. */
            readonly role_grant_id: string;
        };
        /** @description Gives a visit or a pack for nothing. It is worth nothing in the books, so no income comes of it. */
        readonly GivePass: {
            readonly person_id: string;
            readonly product_id: string;
        };
        readonly GiveRole: {
            readonly person_id: string;
            readonly role: components["schemas"]["RoleChoice"];
            /**
             * @description Without one, the role is for the whole company. That of an owner or an admin always is.
             * @default null
             */
            readonly studio_id: string | null;
        };
        /** @description From now on this merchant runs on Openmind: its clients can book. */
        readonly GoLive: {
            /**
             * @description It may be left out when the company has only one.
             * @default null
             */
            readonly merchant_id: string | null;
        };
        readonly GrantInfo: {
            readonly api_grant_id: string;
            readonly expires_at: string;
            readonly granted_at: string;
            /** @description It has a key, and no person takes part when it signs in. */
            readonly is_key: boolean;
            /** @description To the hour. */
            readonly last_used_at?: string | null;
            readonly person_id: string;
            readonly person_name: string;
            readonly program: string;
            readonly scopes: readonly components["schemas"]["ApiScope"][];
        };
        readonly Grants: {
            /** @description What an assistant is given to connect: our MCP server. */
            readonly address: string;
            readonly items: readonly components["schemas"]["GrantInfo"][];
            /** @description What an API key can be allowed. */
            readonly scopes: readonly components["schemas"]["ApiScope"][];
        };
        /** @description Where an account stands in a statement. */
        readonly Group: ("income" | "cost") | "has" | "owes" | "start";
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
        /** @description A level that staff gave by hand. */
        readonly HeldClientLevel: {
            readonly client_level_id: string;
            readonly last_day?: string | null;
            readonly name: string;
            readonly person_level_id: string;
        };
        readonly HeldPermission: {
            readonly permission: components["schemas"]["Permission"];
            /** @description Without one, it counts in the whole company. */
            readonly studio_id?: string | null;
        };
        readonly HeldRole: {
            /** @description Of a role the company made. The app has the names of the others, in each language. */
            readonly custom_name?: string | null;
            readonly role: components["schemas"]["RoleChoice"];
            /** @description Without one, the role is held in the whole company. */
            readonly studio_id?: string | null;
        };
        readonly HideFeedPost: {
            readonly feed_id: string;
            /** @description `false` shows it again. */
            readonly hidden: boolean;
            readonly post_id: string;
        };
        /** @description How much someone should work in a week. Nothing means that nobody said. */
        readonly HourLimits: {
            /**
             * Format: uint16
             * @description More than this needs a reason.
             * @default null
             */
            readonly most_minutes: number | null;
            /**
             * Format: uint16
             * @description A normal week.
             * @default null
             */
            readonly usual_minutes: number | null;
        };
        readonly IdeaCreated: {
            readonly idea_id: string;
        };
        readonly IdeaInfo: {
            readonly author_id: string;
            readonly idea_id: string;
            readonly note: string;
            readonly plan_id?: string | null;
            /**
             * Format: uint32
             * @description How many posts came from it, without the cancelled ones.
             */
            readonly posts: number;
            readonly title: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly Ideas: {
            /** @description The newest first. */
            readonly items: readonly components["schemas"]["IdeaInfo"][];
        };
        /**
         * @description What sales brought in and what stayed, without tax and tips. What went back as credit stayed. What
         *     was paid from a gift card or with credit came in before, so it does not count again.
         */
        readonly Income: {
            /** @description Whole cents: 1999 is 19.99 */
            readonly amount: number;
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
        };
        readonly Instance: {
            readonly api: components["schemas"]["ApiVersions"];
            readonly brand: components["schemas"]["Brand"];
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
            readonly description: string;
            /** @description As clients know them. */
            readonly name: string;
            /** @default  */
            readonly summary: string;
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
        /** @description The member stays after all. */
        readonly KeepMembership: {
            readonly membership_id: string;
        };
        /** @description The same, by the member. */
        readonly KeepMyMembership: {
            readonly membership_id: string;
        };
        readonly KindInfo: {
            /**
             * Format: uint16
             * @description What one usually takes.
             */
            readonly minutes: number;
            readonly name: string;
            readonly task_kind_id: string;
        };
        readonly KindPlan: {
            /**
             * Format: uint16
             * @description What one usually takes.
             */
            readonly minutes: number;
            readonly name: string;
            /**
             * @description Missing for a new one.
             * @default null
             */
            readonly task_kind_id: string | null;
        };
        readonly KindRule: {
            readonly kind: components["schemas"]["PostKind"];
            readonly look: components["schemas"]["Look"];
            readonly media: components["schemas"]["MediaRule"];
            /** @description `None`: the network shows no text beside it. */
            readonly text?: components["schemas"]["TextLimit"] | null;
            readonly title: components["schemas"]["TitleRule"];
        };
        /** @description A row of the board. */
        readonly LaneInfo: {
            readonly name: string;
            readonly task_lane_id: string;
        };
        readonly LanePlan: {
            readonly name: string;
            /**
             * @description Missing for a new one.
             * @default null
             */
            readonly task_lane_id: string | null;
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
        /** @description After a late cancel. */
        readonly LateRule: "give_back" | "keep_use";
        /** @description Gives up the order, so that its form takes no money any more. */
        readonly LeaveCheckout: {
            readonly order_id: string;
        };
        /** @description Takes one person out of a course. */
        readonly LeaveCourse: {
            readonly course_run_id: string;
            readonly person_id: string;
            readonly studio_id: string;
        };
        /** @description When a membership is over. */
        readonly LeaveWhen: "today" | "as_agreed" | "paid_days_over";
        /** @description Lets go of the bill of a private session that nobody paid. */
        readonly LetBillGo: {
            readonly order_id: string;
        };
        /** @description The level that counts for someone today. */
        readonly LevelNow: {
            readonly client_level_id: string;
            /** @description The last day it counts, if there is one. */
            readonly last_day?: string | null;
            readonly name: string;
        };
        /** @description What a line is about, once it was compared with what we know. */
        readonly LineKind: "payout" | "payment" | "refund" | "unused" | "paid_back_there" | "dispute" | "provider_fee" | "elsewhere" | "unknown";
        /** @description What happens to an address in the text. */
        readonly LinkRule: "clickable" | "only_in_profile";
        readonly LocationCreated: {
            readonly location_id: string;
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
        /**
         * @description About how a post looks to those who scroll past it. The networks publish little about this and
         *     change it often, so nothing is refused because of it.
         */
        readonly Look: {
            readonly frame: components["schemas"]["Frame"];
            /**
             * Format: uint16
             * @description The letters of the text that show before one has to tap "more". `None`: all of them.
             */
            readonly letters_shown?: number | null;
        };
        /** @description Makes a backup now, and not only tonight. */
        readonly MakeBackup: Record<string, never>;
        /** @description Messages go to it from now on. */
        readonly MakeMainContact: {
            readonly contact_point_id: string;
            readonly person_id: string;
        };
        /** @description Everything between two days. */
        readonly MarketingCalendar: {
            readonly plans: readonly components["schemas"]["MarketingPlanInfo"][];
            /** @description The earliest first. Without the cancelled ones. */
            readonly posts: readonly components["schemas"]["PostInfo"][];
            /** @description The clock of the two days. */
            readonly time_zone: string;
        };
        readonly MarketingCodeInfo: {
            readonly code: string;
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            readonly discount_id: string;
            readonly from: string;
            /** @description Whose sales it is for. Two merchants can have a code of the same name. */
            readonly merchant_name: string;
            readonly off: components["schemas"]["CodeOff"];
            readonly plan_id?: string | null;
            /** @description The days of the code are days there. */
            readonly time_zone: string;
            /** @description The first moment it no longer works. */
            readonly until?: string | null;
            /** @description Whether it can be used now. */
            readonly works: boolean;
        };
        readonly MarketingCodes: {
            readonly items: readonly components["schemas"]["MarketingCodeInfo"][];
        };
        readonly MarketingPlanCreated: {
            readonly plan_id: string;
        };
        readonly MarketingPlanInfo: {
            readonly first_day: string;
            readonly goal?: components["schemas"]["PlanGoal"] | null;
            readonly last_day: string;
            readonly name: string;
            readonly plan_id: string;
            /** @description The campaign name in every link of the plan. */
            readonly tag: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly MarketingPlans: {
            readonly items: readonly components["schemas"]["MarketingPlanInfo"][];
        };
        /** @description Someone did not come. The studio's rules say what becomes of the visit. */
        readonly MarkNoShow: {
            readonly booking_id: string;
            readonly studio_id: string;
        };
        /** @description A person has posted it by hand. */
        readonly MarkPosted: {
            /**
             * @description Where it stands, beginning with `https://`.
             * @default null
             */
            readonly link: string | null;
            readonly post_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly Me: {
            readonly family_name: string;
            readonly given_name: string;
            readonly has_password: boolean;
            /** @description As a client. */
            readonly level?: components["schemas"]["LevelNow"] | null;
            /** @description What the roles let them do. The app shows only that. */
            readonly permissions: readonly components["schemas"]["HeldPermission"][];
            readonly person_id: string;
            /** @description Empty for a client. */
            readonly roles: readonly components["schemas"]["HeldRole"][];
            /** @description The second factors that would be asked for at the next sign-in. */
            readonly second_ways: readonly components["schemas"]["SecondWay"][];
            /** @description Whether they may take serious steps now, such as a refund, without signing in again. */
            readonly strong: boolean;
        };
        readonly MediaInfo: {
            /** @description Where staff who are signed in can load it from. A clip also in pieces. */
            readonly address: string;
            /** @description What a screen reader says in place of it. Empty until someone writes it. */
            readonly alt_text: string;
            /** @description Who took it. May be empty. */
            readonly credit: string;
            /** Format: uint32 */
            readonly height: number;
            readonly media_id: string;
            /** @description Such as `image/jpeg` or `video/mp4`. */
            readonly media_type: string;
            readonly people: components["schemas"]["PeopleShown"];
            /**
             * Format: uint32
             * @description Only a clip has them.
             */
            readonly seconds?: number | null;
            /** @description The same for the small copy of a picture, if there is one. */
            readonly small_address?: string | null;
            /** @description Words to find it by, in small letters. */
            readonly tags: readonly string[];
            readonly title: string;
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
            /** Format: uint32 */
            readonly width: number;
        };
        /** @enum {string} */
        readonly MediaKinds: "pictures" | "videos" | "either";
        readonly MediaList: {
            /** @description The newest first. */
            readonly items: readonly components["schemas"]["MediaInfo"][];
        };
        readonly MediaRule: {
            readonly kinds: components["schemas"]["MediaKinds"];
            /** Format: uint8 */
            readonly least: number;
            /**
             * Format: uint32
             * @description Of each video.
             */
            readonly least_seconds: number;
            /** Format: uint8 */
            readonly most: number;
            /** Format: uint32 */
            readonly most_seconds: number;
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
            /** @description For each period, before tax that is added. Missing for who may not see it. */
            readonly price?: number | null;
            readonly product_id: string;
            readonly started_on: string;
            readonly state: components["schemas"]["MembershipState"];
        };
        readonly Memberships: {
            readonly items: readonly components["schemas"]["MembershipInfo"][];
        };
        readonly MembershipState: ("active" | "frozen" | "ended") | "pending" | "past_due" | "ending";
        readonly MerchantCards: {
            readonly account?: components["schemas"]["CardAccount"] | null;
            readonly merchant_id: string;
            readonly merchant_name: string;
        };
        readonly MerchantInfo: {
            readonly merchant_id: string;
            readonly name: string;
            /** @description Clients can book only with one that is `live`. */
            readonly state: components["schemas"]["MerchantState"];
        };
        readonly MerchantState: ("setup" | "live" | "paused") | "shadow";
        readonly Mismatch: {
            /** @description How much more the books say. A debt counts as below zero. */
            readonly over: number;
            readonly part: components["schemas"]["CheckedPart"];
        };
        /** @description When someone does not come. */
        readonly MissedRule: "keep_use" | "give_back" | "do_not_mark";
        readonly MissingForm: {
            readonly before: string;
            /** Format: uint32 */
            readonly edition: number;
            readonly form_id: string;
            readonly kind: components["schemas"]["FormKind"];
            /** @description By language. */
            readonly title: {
                readonly [key: string]: string;
            };
        };
        /**
         * @description Whether real money moves. Stripe has a separate world to try things in.
         * @enum {string}
         */
        readonly MoneyKind: "real" | "test";
        readonly MoneyStatement: {
            /** @description What the last check found. Nothing before the first one. */
            readonly check?: components["schemas"]["BooksCheck"] | null;
            /** @description The last day of the last closed month. */
            readonly closed_through?: string | null;
            /** @description Whole cents: 1999 is 19.99 */
            readonly costs: number;
            /** @description Three letters, such as `USD`. Every amount is in it. */
            readonly currency: string;
            /** @description What was earned and what it cost, over the days asked for. */
            readonly earned: readonly components["schemas"]["StatementLine"][];
            /** @description Whole cents: 1999 is 19.99 */
            readonly income: number;
            readonly merchant_id: string;
            readonly merchant_name: string;
            /** @description All merchants of the company, whose books can be asked for in the same way. */
            readonly merchants: readonly components["schemas"]["BookOwner"][];
            /** @description Income less costs. */
            readonly result: number;
            /** @description What the studio has and owes at the end of the last day. */
            readonly standing: readonly components["schemas"]["StatementLine"][];
        };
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
            readonly instructor_id: string | null;
            readonly starts_at: string;
        };
        /** @description The same for a client, at any time that the instructor and a room are free. */
        readonly MoveAppointmentForClient: {
            readonly booking_id: string;
            /** @default null */
            readonly instructor_id: string | null;
            readonly starts_at: string;
            readonly studio_id: string;
        };
        /** @description Another time for a post that waits for approval or for its time. The approval stays. */
        readonly MovePost: {
            readonly post_id: string;
            /** Format: uint32 */
            readonly version: number;
            readonly when: components["schemas"]["PostWhen"];
        };
        /** @description Brings a task to a column, a row and a place there. */
        readonly MoveTask: {
            /**
             * @description The task that comes right after it. Nothing means the end of the column.
             * @default null
             */
            readonly before: string | null;
            readonly state: components["schemas"]["TaskState"];
            readonly task_id: string;
            /**
             * @description Nothing means in no row.
             * @default null
             */
            readonly task_lane_id: string | null;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly MyForms: {
            /** @description The newest first. */
            readonly signed: readonly components["schemas"]["SignedForm"][];
            readonly to_sign: readonly components["schemas"]["FormToSign"][];
        };
        readonly MyPlace: {
            readonly address: string;
            readonly client_place_id: string;
            readonly label: string;
        };
        readonly MyPlaces: {
            readonly items: readonly components["schemas"]["MyPlace"][];
        };
        readonly NamedRole: {
            readonly permissions: readonly components["schemas"]["Permission"][];
            readonly role: components["schemas"]["Role"];
        };
        /** @enum {string} */
        readonly Network: "instagram" | "facebook" | "google_business" | "tiktok" | "youtube" | "threads" | "pinterest" | "linkedin";
        /** @description What a network takes. */
        readonly NetworkInfo: {
            readonly network: components["schemas"]["Network"];
            readonly rules: components["schemas"]["NetworkRules"];
        };
        readonly NetworkRules: {
            /** @description The network passes a description of each picture on to screen readers. */
            readonly alt_text: boolean;
            /** @description The studio's own first comment under the post. */
            readonly first_comment: boolean;
            readonly kinds: readonly components["schemas"]["KindRule"][];
            readonly links: components["schemas"]["LinkRule"];
            /** Format: uint8 */
            readonly most_hashtags?: number | null;
            /** Format: uint8 */
            readonly most_mentions?: number | null;
            /** Format: uint16 */
            readonly posts_in_24h?: number | null;
        };
        readonly Networks: {
            readonly items: readonly components["schemas"]["NetworkInfo"][];
        };
        /** @description What one person does with someone they have never had before. */
        readonly NewClients: ("at_once" | "ask_first") | "closed";
        /** @description The tags of the address a person came in with, told after they signed in. */
        readonly NoteArrival: {
            /** @description `utm_campaign`: the tag of a plan. Any other is left out. */
            readonly campaign: string;
            /** @description `utm_medium`, such as `social`. */
            readonly medium: string;
            /** @description `utm_source`, such as `instagram`. It counts as `other` when no link of the plan has it. */
            readonly source: string;
        };
        readonly NoteGoalReached: {
            readonly goal: components["schemas"]["ExperimentGoal"];
            readonly visitor: string;
        };
        /** @description Notes that such money went back in another way: at Stripe itself, or by hand. */
        readonly NoteMoneyReturned: {
            readonly payment_id: string;
            readonly reason: string;
        };
        /** @description The desk saw the form signed on paper. */
        readonly NotePaperForm: {
            /**
             * Format: uint32
             * @description The one on the paper.
             */
            readonly edition: number;
            readonly form_id: string;
            readonly person_id: string;
            readonly studio_id: string;
        };
        /** @description A visitor had the tested part on their screen. */
        readonly NoteVersionSeen: {
            readonly experiment_id: string;
            /**
             * @description The one that was shown. The shares may have moved since it was chosen, so without it a
             *     visitor can be counted for another one.
             * @default null
             */
            readonly version_id: string | null;
            /** @description A random id that the site made for this browser, of 16 to 64 letters, digits and dashes. */
            readonly visitor: string;
        };
        /** @description Something in the account that the books cannot tell the whole of. */
        readonly OddMove: {
            /** @description Below zero, it left the account. */
            readonly amount: number;
            readonly at: string;
            readonly currency: string;
            /**
             * @description A `dispute`, a refund that was made at Stripe itself (`paid_back_there`), or something
             *     `unknown`.
             */
            readonly kind: components["schemas"]["LineKind"];
            /** @description The sale that it is about. */
            readonly order_id?: string | null;
            /** @description Its number at Stripe. */
            readonly reference: string;
        };
        readonly Offer: {
            readonly copy: {
                readonly [key: string]: components["schemas"]["ProductCopy"];
            };
            readonly coverage: readonly components["schemas"]["CoverageLine"][];
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            readonly merchant_id: string;
            /** @description What someone new pays, where that is less. */
            readonly new_client_price?: number | null;
            /**
             * @description What everyone pays now. Nothing for a gift card, whose buyer chooses the amount, and nothing
             *     for what only new clients can buy, or only people with some tag.
             */
            readonly price?: number | null;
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
        readonly OfficeOption: {
            readonly appointment_option_id: string;
            readonly option: components["schemas"]["OptionPlan"];
            /**
             * Format: uint32
             * @description To send with the next change. It differs once anything in it does.
             */
            readonly version: number;
        };
        readonly OfficeOptions: {
            readonly items: readonly components["schemas"]["OfficeOption"][];
        };
        readonly OfficeSchedule: {
            readonly items: readonly components["schemas"]["OfficeSession"][];
            readonly time_zone: string;
        };
        readonly OfficeSession: {
            /** @description Set for a private session. It is moved with `move_appointment_for_client`. */
            readonly appointment_option_id?: string | null;
            /**
             * Format: uint32
             * @description How many have a place, in the room and online.
             */
            readonly booked: number;
            readonly cancelled_reason?: string | null;
            /** @description Someone changed it apart from its series. */
            readonly changed: boolean;
            /** @description Set when it is at the client's place. */
            readonly client_place_id?: string | null;
            readonly course_run_id?: string | null;
            readonly plan: components["schemas"]["Plan"];
            readonly series_id?: string | null;
            readonly service_id: string;
            readonly session_id: string;
            readonly state: components["schemas"]["SessionState"];
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
            /** Format: uint32 */
            readonly waiting: number;
            readonly when: components["schemas"]["When"];
        };
        /** @description When hours count. */
        readonly OnDays: {
            /** @constant */
            readonly type: "every";
            readonly weekday: components["schemas"]["Day"];
        } | {
            /** @description Such as `2027-01-05`. */
            readonly day: string;
            /** @constant */
            readonly type: "only";
        };
        /** @description Shows a draft to everyone, with all of its sessions. */
        readonly OpenCourseRun: {
            readonly course_run_id: string;
            readonly studio_id: string;
        };
        /** @description Hours in which someone can be booked, on the studio's clock. */
        readonly OpenHours: {
            /** @description Such as `09:30`. */
            readonly from: string;
            readonly on: components["schemas"]["OnDays"];
            /** @description False takes these hours out of the usual ones, only for a single day. */
            readonly open: boolean;
            /** @description `00:00` is the end of the day. */
            readonly until: string;
        };
        readonly OpenRequest: {
            readonly family_name: string;
            readonly given_name: string;
            readonly person_id: string;
            readonly request: components["schemas"]["RequestInfo"];
        };
        readonly OpenRequests: {
            /** @description The one that waits the longest first. */
            readonly items: readonly components["schemas"]["OpenRequest"][];
        };
        /** @description Shows a draft to everyone. */
        readonly OpenSession: {
            readonly session_id: string;
            readonly studio_id: string;
        };
        /** @description Shows a studio to everyone. */
        readonly OpenStudio: {
            readonly studio_id: string;
        };
        readonly OptionCopy: {
            /** @description Such as "60 minutes". */
            readonly name: string;
            /**
             * @description One or two sentences for a list.
             * @default
             */
            readonly summary: string;
        };
        readonly OptionInstructor: {
            readonly instructor_id: string;
            /** @description What it costs with them, where that differs. */
            readonly own_price?: number | null;
        };
        /** @description One way to have a private service, such as "60 minutes, alone, at the studio". */
        readonly OptionPlan: {
            /**
             * Format: uint16
             * @default 0
             */
            readonly after_minutes: number;
            /**
             * Format: uint16
             * @description Minutes to set up. They block the calendar, and clients do not see them.
             * @default 0
             */
            readonly before_minutes: number;
            /** @description By language. It must have the company's own. */
            readonly copy: {
                readonly [key: string]: components["schemas"]["OptionCopy"];
            };
            /**
             * @description Only for `deposit`, and needed there.
             * @default null
             */
            readonly deposit: components["schemas"]["Deposit"] | null;
            readonly held_at: components["schemas"]["HeldAt"];
            /** Format: uint32 */
            readonly minutes: number;
            readonly paid: components["schemas"]["PaidWhen"];
            /**
             * Format: uint16
             * @description How many days someone has to pay the bill. Only for `invoice`, and needed there.
             * @default null
             */
            readonly pay_days: number | null;
            /**
             * Format: uint16
             * @description How many the client can bring, and the client too.
             */
            readonly people_max: number;
            /**
             * Format: uint32
             * @description The lowest is shown first.
             * @default 0
             */
            readonly position: number;
            /** @description A single visit. Its price is what the session costs. */
            readonly product_id: string;
            /**
             * @description Any one of these is used. None means that no room is needed.
             * @default []
             */
            readonly room_ids: readonly string[];
            /** @description A service of the kind `appointment`. */
            readonly service_id: string;
            readonly staff: readonly components["schemas"]["OptionStaff"][];
            /**
             * Format: uint16
             * @description Visits it takes from a pass, however many people come.
             */
            readonly uses: number;
            readonly way: components["schemas"]["Way"];
        };
        /** @description Someone who gives the session. */
        readonly OptionStaff: {
            /**
             * @description What it costs with them. Nothing means the same as with everyone else.
             * @default null
             */
            readonly own_product_id: string | null;
            readonly person_id: string;
        };
        /** @description Says which level is above which. */
        readonly OrderClientLevels: {
            /** @description All of them, the lowest first. */
            readonly client_level_ids: readonly string[];
        };
        readonly OrderInfo: {
            /** @description Sold by staff, and not bought on the web or billed by itself. */
            readonly at_desk: boolean;
            readonly buyer_id?: string | null;
            readonly buyer_name?: string | null;
            readonly created_at: string;
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            /** @description Whole cents: 1999 is 19.99 */
            readonly discount: number;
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
            /** @description When the private session begins that it is the bill of. */
            readonly session_at?: string | null;
            /** @description Set when it began on a website of the studio. */
            readonly site?: components["schemas"]["OrderSite"] | null;
            readonly state: components["schemas"]["OrderState"];
            readonly studio_id: string;
            /** @description Whole cents: 1999 is 19.99 */
            readonly subtotal: number;
            /** @description Whole cents: 1999 is 19.99 */
            readonly tax: number;
            /** @description The clock of the studio, such as `America/New_York`. */
            readonly time_zone: string;
            /** @description Whole cents: 1999 is 19.99 */
            readonly tip: number;
            /** @description Whole cents: 1999 is 19.99 */
            readonly tip_refunded: number;
            /** @description Whole cents: 1999 is 19.99 */
            readonly total: number;
        };
        readonly OrderLineInfo: {
            /** @description Whole cents: 1999 is 19.99 */
            readonly discount: number;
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
            /** @description Whole cents: 1999 is 19.99 */
            readonly refunded: number;
            /** @description Whole cents: 1999 is 19.99 */
            readonly tax: number;
            /** @description With tax. */
            readonly total: number;
            /** @description Whole cents: 1999 is 19.99 */
            readonly unit: number;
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
        /** @description What booking would do now. */
        readonly Outlook: ("uses_pass" | "pay_at_desk" | "pay_now") | "can_wait" | "booked" | "not_possible";
        readonly OutsideService: {
            readonly name: string;
            readonly provider: components["schemas"]["Provider"];
        };
        readonly OutsideStarted: {
            /** @description Where to send the person. */
            readonly address: string;
            /**
             * @description To keep in this browser until the person comes back. It is not in the address, so nobody
             *     can make someone finish a sign-in that they did not begin.
             */
            readonly browser_secret: string;
            /** @description The service sends the same text back as `state`. */
            readonly challenge_id: string;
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
            /** @description With tax. */
            readonly total: number;
        };
        /** @description The person who may do everything. More owners can be added later. */
        readonly Owner: {
            readonly email: string;
            readonly family_name: string;
            readonly given_name: string;
        };
        /**
         * @description A place in a class that an order is for, as it is now. An order can be paid and the place be
         *     gone: then they have the pass, and the page must say so.
         */
        readonly PaidPlace: {
            readonly booking_id: string;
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
        readonly PassGiven: {
            readonly pass_id: string;
        };
        readonly PassInfo: {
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
            /** @description The last good day, once it is known. */
            readonly until?: string | null;
        };
        /** @description What to ask the browser or phone for. Texts of bytes are base64url, here and in the answers. */
        readonly PasskeyAsk: {
            readonly challenge: string;
            /** @description The passkeys that would do. Empty: any that the person picks. */
            readonly credential_ids: readonly string[];
            /** @description The host that the passkeys belong to: the "relying party id". */
            readonly site: string;
        };
        readonly PasskeyInfo: {
            readonly created_at: string;
            readonly credential_id: string;
            readonly label: string;
            readonly last_used_at?: string | null;
        };
        /** @description The use of a passkey, as the browser or phone gives it. */
        readonly PasskeyProof: {
            readonly authenticator_data: string;
            readonly client_data: string;
            readonly credential_id: string;
            readonly signature: string;
        };
        readonly Passkeys: {
            readonly items: readonly components["schemas"]["PasskeyInfo"][];
        };
        readonly PasskeySignInStarted: {
            readonly challenge_id: string;
            readonly passkey: components["schemas"]["PasskeyAsk"];
        };
        /** @description What the browser or phone needs to make a passkey. */
        readonly PasskeyStarted: {
            /** @description What tells this account from another, such as an email address. */
            readonly account: string;
            /** @description COSE numbers, the best first. */
            readonly algorithms: readonly number[];
            readonly challenge: string;
            readonly challenge_id: string;
            readonly company_name: string;
            /** @description Passkeys the person has already, so the same device is not added twice. */
            readonly credential_ids: readonly string[];
            /** @description The "user id" of the passkey, as text and not as base64url. */
            readonly person_id: string;
            readonly person_name: string;
            /** @description The host that it will belong to: the "relying party id". */
            readonly site: string;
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
        readonly PasswordSignIn: {
            readonly client: components["schemas"]["Client"];
            readonly email: string;
            readonly password: string;
        };
        readonly PauseExperiment: {
            readonly experiment_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly PayHours: {
            readonly from: string;
            /** @description By person, then by day. */
            readonly lines: readonly components["schemas"]["PayLine"][];
            readonly until: string;
        };
        readonly PayLine: {
            readonly day: string;
            /** Format: uint16 */
            readonly minutes: number;
            readonly note: string;
            readonly person: string;
            readonly person_id: string;
            /** @description Only what is approved should be paid. */
            readonly state: components["schemas"]["WeekState"];
            readonly task?: string | null;
        };
        readonly Payment: ("pass" | "order") | "deposit" | "bill" | "open" | "not_needed";
        /** @description Why no money came. */
        readonly PaymentFailure: "declined" | "declined_for_good" | "needs_person" | "not_taken" | "given_up" | "sent_back";
        readonly PaymentInfo: {
            /** @description Whole cents: 1999 is 19.99 */
            readonly amount: number;
            readonly payment_id: string;
            /** @description Also what is still on its way back. */
            readonly refunded: number;
            readonly with: components["schemas"]["Tender"];
        };
        readonly PaymentState: ("starting" | "processing" | "cancelling" | "succeeded" | "failed" | "cancelled") | "needs_client" | "uncertain";
        /** @description Begins to pay a bill of a membership in the card form. The card is kept for the next ones. */
        readonly PayMyBill: {
            readonly order_id: string;
        };
        readonly PayoutInfo: {
            /** @description Below zero, Stripe took it from the bank. */
            readonly amount: number;
            readonly arrives_on: string;
            /** @description The part of it that was not paid here. */
            readonly elsewhere: number;
            readonly payout_id: string;
            readonly state: components["schemas"]["PayoutState"];
        };
        /**
         * @description What Stripe has for a merchant, and what it sent to the bank. The same account may take money
         *     that was not paid here, such as on an old website. The books do not have that.
         */
        readonly Payouts: {
            readonly currency: string;
            /**
             * @description It should have been read again since then. The account is disconnected, or something is in the
             *     way.
             */
            readonly is_behind: boolean;
            /** @description The newest first. */
            readonly items: readonly components["schemas"]["PayoutInfo"][];
            readonly merchant_id: string;
            /** @description Until when the account was read. Nothing when the merchant takes no cards. */
            readonly read_until?: string | null;
            /** @description Of the last 90 days, what a person has to look at in Stripe. */
            readonly to_look_at: readonly components["schemas"]["OddMove"][];
            /** @description What was in the account then, and is on the way to the bank next. */
            readonly waiting: number;
            /** @description The part of it that was not paid here. */
            readonly waiting_elsewhere: number;
        };
        readonly PayoutState: ("on_the_way" | "arrived") | "failed";
        /** @description How often the studio pays: every so many weeks, counted from a Monday. */
        readonly PayPeriod: {
            /** @description The first day of any one of them. */
            readonly first_monday: string;
            /** Format: uint8 */
            readonly weeks: number;
        };
        /** @description Takes the money, and gives what was bought. Together the payments must be the whole total. */
        readonly PaySale: {
            readonly order_id: string;
            readonly payments: readonly components["schemas"]["DeskPayment"][];
        };
        readonly People: {
            readonly items: readonly components["schemas"]["PersonLine"][];
            /** @description Asks for the page that follows, if there is one. */
            readonly next?: string | null;
        };
        /**
         * @description Whether those who can be recognised said yes to being shown.
         * @enum {string}
         */
        readonly PeopleShown: "nobody" | "agreed" | "not_asked_yet";
        /** @description What a role can hold. Each one comes with the first command that needs it. */
        readonly Permission: ("company.edit" | "connections.edit" | "roles.edit" | "schedule.view" | "schedule.edit" | "offer.edit" | "people.view" | "people.edit" | "money.refund" | "money.view" | "money.edit" | "marketing.edit" | "marketing.approve") | "upkeep.act" | "people.sensitive" | "bookings.edit" | "passes.adjust" | "sales.create" | "tasks.edit" | "tasks.approve" | "team.view" | "team.edit";
        readonly PersonCreated: {
            readonly person_id: string;
        };
        readonly PersonDetails: {
            /**
             * @description The day of birth, such as `1990-06-30`.
             * @default null
             */
            readonly born_on: string | null;
            /** @default  */
            readonly family_name: string;
            readonly given_name: string;
            /**
             * @description The language they want to read, such as `en` or `es-US`.
             * @default null
             */
            readonly language: string | null;
            /** @default  */
            readonly pronouns: string;
        };
        readonly PersonLine: {
            readonly archived: boolean;
            /** @description The main one. */
            readonly email?: string | null;
            readonly family_name: string;
            readonly given_name: string;
            readonly person_id: string;
            readonly phone?: string | null;
            readonly tag_ids: readonly string[];
        };
        readonly PersonRecord: {
            readonly archived: boolean;
            readonly contacts: readonly components["schemas"]["Contact"][];
            /** @description Those this person looks after. */
            readonly dependents: readonly components["schemas"]["Guardianship"][];
            readonly details: components["schemas"]["PersonDetails"];
            /** @description Those who look after this person. */
            readonly guardians: readonly components["schemas"]["Guardianship"][];
            /** @description They work here, so only owners and admins change how to reach them. */
            readonly is_staff: boolean;
            readonly levels: readonly components["schemas"]["HeldClientLevel"][];
            readonly person_id: string;
            readonly tag_ids: readonly string[];
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        readonly PlaceAdded: {
            readonly client_place_id: string;
        };
        /** @description Every studio with its rooms, for staff. */
        readonly Places: {
            readonly items: readonly components["schemas"]["StudioPlaces"][];
        };
        /** @description How something is held. A session has it, and so does a series. */
        readonly Plan: {
            /**
             * Format: uint32
             * @description How many people can come. Never more than fit in the room.
             */
            readonly capacity: number;
            /** @default null */
            readonly instructor_id: string | null;
            /** Format: uint32 */
            readonly minutes: number;
            /**
             * Format: uint32
             * @description How many people can join from elsewhere.
             * @default 0
             */
            readonly online_capacity: number;
            /** @default null */
            readonly room_id: string | null;
            /** @description On the studio's clock, such as `09:30`. */
            readonly time: string;
        };
        readonly PlanGoal: {
            readonly measure: components["schemas"]["PlanMeasure"];
            /** Format: uint32 */
            readonly target: number;
        };
        /** @enum {string} */
        readonly PlanMeasure: "visits" | "sign_ups" | "bookings" | "sales" | "new_clients";
        /** @description It says what happened after people saw the plan, not because of it. */
        readonly PlanResult: {
            readonly all: components["schemas"]["ResultCounts"];
            /** @description The same, for each place where its links stand. */
            readonly by_source: readonly components["schemas"]["SourceResult"][];
            /** @description One for each currency. */
            readonly income: readonly components["schemas"]["Income"][];
        };
        /** @description The words of a post. */
        readonly PostBody: {
            /**
             * @description The studio's own first comment, where the network allows it.
             * @default
             */
            readonly first_comment: string;
            /**
             * @description In the order they are shown.
             * @default []
             */
            readonly media: readonly string[];
            /** @default  */
            readonly text: string;
            /**
             * @description Only some networks show one.
             * @default
             */
            readonly title: string;
        };
        readonly PostInfo: {
            readonly approved_by?: string | null;
            /** @description Why it was sent back. */
            readonly approver_note?: string | null;
            readonly author_id: string;
            readonly body: components["schemas"]["PostBody"];
            readonly channel_id: string;
            readonly idea_id?: string | null;
            readonly kind: components["schemas"]["PostKind"];
            /** @description Where it stands. */
            readonly link?: string | null;
            readonly plan_id?: string | null;
            readonly post_id: string;
            /** @description What keeps it from being planned. None: it is ready. */
            readonly problems: readonly components["schemas"]["PostProblem"][];
            /** @description Before it is approved, the time that is asked for. */
            readonly publish_at?: string | null;
            readonly published_at?: string | null;
            readonly state: components["schemas"]["PostState"];
            /** Format: uint32 */
            readonly version: number;
        };
        /** @enum {string} */
        readonly PostingDay: "monday" | "tuesday" | "wednesday" | "thursday" | "friday" | "saturday" | "sunday";
        readonly PostingTime: {
            /** @description On the channel's clock, such as `09:30`. */
            readonly time: string;
            readonly weekday: components["schemas"]["PostingDay"];
        };
        readonly PostKind: ("text" | "video") | "image" | "carousel" | "reel" | "story";
        /** @description What keeps a post from going out. `place` counts the media from 1. */
        readonly PostProblem: {
            /** @constant */
            readonly type: "kind_not_possible";
        } | {
            /** @constant */
            readonly type: "empty";
        } | {
            /** @constant */
            readonly type: "title_missing";
        } | {
            /** Format: uint32 */
            readonly most: number;
            /** Format: uint32 */
            readonly now: number;
            /** @constant */
            readonly type: "title_too_long";
        } | {
            /** @constant */
            readonly type: "title_not_possible";
        } | {
            /** Format: uint32 */
            readonly most: number;
            /** Format: uint32 */
            readonly now: number;
            /** @constant */
            readonly type: "text_too_long";
        } | {
            /** @constant */
            readonly type: "text_not_possible";
        } | {
            /** @constant */
            readonly type: "first_comment_not_possible";
        } | {
            /** Format: uint32 */
            readonly most: number;
            /** Format: uint32 */
            readonly now: number;
            /** @constant */
            readonly type: "too_many_hashtags";
        } | {
            /** Format: uint32 */
            readonly most: number;
            /** Format: uint32 */
            readonly now: number;
            /** @constant */
            readonly type: "too_many_mentions";
        } | {
            /** Format: uint32 */
            readonly least: number;
            /** Format: uint32 */
            readonly now: number;
            /** @constant */
            readonly type: "too_few_media";
        } | {
            /** Format: uint32 */
            readonly most: number;
            /** Format: uint32 */
            readonly now: number;
            /** @constant */
            readonly type: "too_many_media";
        } | {
            /** Format: uint32 */
            readonly place: number;
            /** @constant */
            readonly type: "picture_not_possible";
        } | {
            /** Format: uint32 */
            readonly place: number;
            /** @constant */
            readonly type: "video_not_possible";
        } | {
            /** Format: uint32 */
            readonly least_seconds: number;
            /** Format: uint32 */
            readonly place: number;
            /** @constant */
            readonly type: "video_too_short";
        } | {
            /** Format: uint32 */
            readonly most_seconds: number;
            /** Format: uint32 */
            readonly place: number;
            /** @constant */
            readonly type: "video_too_long";
        } | {
            /** Format: uint32 */
            readonly place: number;
            /** @constant */
            readonly type: "alt_text_missing";
        } | {
            /** Format: uint32 */
            readonly place: number;
            /** @constant */
            readonly type: "people_not_asked";
        };
        readonly Posts: {
            /** @description The newest first. */
            readonly items: readonly components["schemas"]["PostInfo"][];
            /** @description To send as `after` for the next ones. */
            readonly next?: string | null;
        };
        readonly PostsCreated: {
            /** @description In the order of the channels. */
            readonly items: readonly components["schemas"]["PostInfo"][];
        };
        readonly PostState: ("draft" | "waiting_approval" | "publishing" | "published" | "failed" | "cancelled") | "scheduled" | "reminded" | "uncertain";
        readonly PostWhen: {
            /** @constant */
            readonly type: "next_free_time";
        } | {
            readonly at: string;
            /** @constant */
            readonly type: "at";
        };
        readonly PriceInfo: {
            /** @description Whole cents: 1999 is 19.99 */
            readonly amount: number;
            readonly audience: components["schemas"]["Audience"];
            readonly from: string;
            readonly label?: string | null;
            readonly price_id: string;
            /** @description The first moment it no longer holds. */
            readonly until?: string | null;
        };
        readonly PriceSet: {
            readonly price_id: string;
        };
        /** @enum {string} */
        readonly Priority: "high" | "medium" | "low";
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
        readonly ProblemCode: ("unreadable_request" | "too_large" | "wrong_fields" | "needs_idempotency_key" | "needs_sign_in" | "not_allowed" | "not_found" | "changed_meanwhile" | "too_many_requests" | "unavailable") | "key_used_before" | "needs_fresh_sign_in" | "needs_strong_sign_in" | "needs_person" | "on_our_pages_only" | "origin_not_listed" | "turned_off_here" | "wrong_code" | "code_over" | "wrong_password" | "shown_once" | "use_email_code" | "already_there" | "unknown_program" | "last_owner" | "wrong_moment" | "does_not_fit" | "post_not_ready" | "daily_limit" | "in_use" | "room_taken" | "instructor_taken" | "clock_change" | "time_taken" | "ask_first" | "not_open" | "not_open_yet" | "booking_closed" | "session_full" | "no_usable_pass" | "pass_frozen" | "course_only" | "already_joined" | "booked_elsewhere" | "not_live" | "no_cards" | "no_marketing_email" | "no_postal_address" | "their_own_no" | "unknown_discount" | "discount_over" | "discount_used" | "discount_not_for_this" | "unknown_gift_card" | "gift_card_over" | "needs_review" | "already_set_up" | "not_set_up" | "service_unavailable";
        readonly ProductCopy: {
            readonly name: string;
            /**
             * @description One or two sentences for a list.
             * @default
             */
            readonly summary: string;
        };
        readonly ProductCreated: {
            readonly product_id: string;
        };
        readonly ProductInfo: {
            readonly client_level_id?: string | null;
            /** @description By language. The company's own language is always there. */
            readonly copy: {
                readonly [key: string]: components["schemas"]["ProductCopy"];
            };
            readonly coverage: readonly components["schemas"]["CoverageLine"][];
            /** @description Three letters, such as `USD`. Every amount of this product is in it. */
            readonly currency: string;
            readonly digital: components["schemas"]["Digital"];
            readonly merchant_id: string;
            readonly on_sale: boolean;
            /** @description Those that hold now, and those that come. */
            readonly prices: readonly components["schemas"]["PriceInfo"][];
            readonly product_id: string;
            readonly tax_rate_id?: string | null;
            readonly terms: components["schemas"]["ProductTerms"];
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        readonly Products: {
            readonly items: readonly components["schemas"]["ProductInfo"][];
            /** @description Who can sell something new. */
            readonly sellers: readonly components["schemas"]["Seller"][];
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
            /** @description Whole cents: 1999 is 19.99 */
            readonly sign_up_fee: number;
            /** @constant */
            readonly type: "membership";
            readonly uses: components["schemas"]["UsesPerPeriod"];
        } | {
            readonly run: string;
            /** @constant */
            readonly type: "course";
        } | {
            /** @description Amounts to choose from. */
            readonly choices: readonly number[];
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
        readonly ProgramInfo: {
            /** @description What the program sends as `client_id`. */
            readonly client_id: string;
            readonly name: string;
            readonly redirect_uris: readonly string[];
        };
        readonly Programs: {
            readonly items: readonly components["schemas"]["ProgramInfo"][];
        };
        readonly ProjectCreated: {
            readonly project_id: string;
        };
        readonly ProjectInfo: {
            /** @description The name of who leads it, also of someone who has left. */
            readonly leader?: string | null;
            readonly plan: components["schemas"]["ProjectPlan"];
            readonly project_id: string;
            /**
             * Format: uint32
             * @description Its tasks, without those that were given up.
             */
            readonly tasks: number;
            /** Format: uint32 */
            readonly tasks_done: number;
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        /** @description Something larger, which takes several tasks. */
        readonly ProjectPlan: {
            /** @default null */
            readonly due_on: string | null;
            /**
             * @description Who leads it.
             * @default null
             */
            readonly led_by: string | null;
            readonly name: string;
            /** @default null */
            readonly starts_on: string | null;
            readonly state: components["schemas"]["ProjectState"];
        };
        readonly ProjectState: ("open" | "done") | "dropped";
        /** @description How a person proved who they are. */
        readonly Proof: ("email_code" | "password" | "passkey" | "authenticator" | "recovery_code") | "outside";
        /** @description Proposes up to 50 changes. Nothing happens until they are applied. */
        readonly ProposeChanges: {
            readonly changes: readonly components["schemas"]["ProposedChange"][];
            /** @description What they are for, in the words of the person, such as `Classes for January`. */
            readonly title: string;
        };
        readonly ProposedChange: {
            /** @description The name of the action, such as `create_series`. */
            readonly action: string;
            /**
             * @description What the action takes. In place of an id that an earlier change makes, write
             *     `{ "made_by": 1, "field": "service_id" }`: the field `service_id` in the answer of the
             *     first change.
             */
            readonly input: {
                readonly [key: string]: unknown;
            };
        };
        /**
         * @description A new one is a line here, and what it is in [`Provider::facts`].
         * @enum {string}
         */
        readonly Provider: "google" | "apple";
        readonly ProviderInfo: {
            /** @description Our name there. Missing while it is off. */
            readonly client_id?: string | null;
            readonly name: string;
            readonly provider: components["schemas"]["Provider"];
            /** @description To enter at the service as the place where people come back. */
            readonly return_address: string;
        };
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
        /**
         * @description Puts the draft before people. It says once more what the draft says, so whoever agrees to it sees
         *     the text that people will sign.
         */
        readonly PublishForm: {
            /** @description If the draft says something else, nothing is published. */
            readonly content: components["schemas"]["FormBody"];
            readonly form_id: string;
            readonly sign_again: components["schemas"]["SignAgain"];
            /**
             * Format: uint16
             * @default null
             */
            readonly valid_days: number | null;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly Question: {
            /** @description By language, the same ones as the form. */
            readonly ask: {
                readonly [key: string]: string;
            };
            /** @description What the answer is kept under: small letters, digits and `_`. */
            readonly key: string;
            readonly kind: components["schemas"]["QuestionKind"];
            /** @default false */
            readonly required: boolean;
            /**
             * @description Only for those who may see what is sensitive, and the instructor. Not for the front desk.
             * @default false
             */
            readonly sensitive: boolean;
        };
        readonly QuestionKind: {
            /** @constant */
            readonly type: "text";
        } | {
            /** @constant */
            readonly type: "yes_no";
        } | {
            /** @description Each by language. */
            readonly options: readonly {
                readonly [key: string]: string;
            }[];
            /** @constant */
            readonly type: "one_of";
        };
        /**
         * @description For the day the phone is lost. They are shown once, and each works once. Empty if the person has
         *     some already, from another second factor.
         */
        readonly RecoveryCodes: {
            readonly codes: readonly string[];
        };
        readonly Refunded: {
            readonly order: components["schemas"]["OrderInfo"];
            readonly refund_id: string;
        };
        readonly RefundInfo: {
            /** @description Whole cents: 1999 is 19.99 */
            readonly amount: number;
            readonly at: string;
            readonly back_to: components["schemas"]["BackTo"];
            /** @description Nothing for the tip. */
            readonly order_line_id?: string | null;
            readonly payment_id: string;
            readonly refund_id: string;
            /** @description One that failed counts for nothing: the money is still at the studio. */
            readonly state: components["schemas"]["RefundState"];
        };
        /** @description Pays back some or all of one line, or of the tip. */
        readonly RefundOrder: {
            /** @description What becomes of the pass. It means nothing for other things. */
            readonly after: components["schemas"]["AfterRefund"];
            /** @description With tax. */
            readonly amount: number;
            readonly back_to: components["schemas"]["BackTo"];
            readonly order_id: string;
            /**
             * @description Nothing for the tip.
             * @default null
             */
            readonly order_line_id: string | null;
            /** @description The payment the money came with. */
            readonly payment_id: string;
            readonly reason: string;
        };
        /** @enum {string} */
        readonly RefundState: "starting" | "processing" | "succeeded" | "failed" | "uncertain";
        readonly RefuseChanges: {
            readonly change_set_id: string;
        };
        readonly Reminders: {
            /**
             * Format: uint16
             * @description 0 is never. Missing for someone who left it to the studio.
             */
            readonly hours_before?: number | null;
        };
        readonly RemoveAuthenticator: Record<string, never>;
        /** @description Deletes the address for good, such as one that was written down wrong. */
        readonly RemoveClientPlace: {
            readonly client_place_id: string;
            readonly studio_id: string;
        };
        readonly RemoveContact: {
            readonly contact_point_id: string;
            readonly person_id: string;
        };
        readonly RemoveFeed: {
            readonly feed_id: string;
        };
        readonly RemoveGuardian: {
            readonly dependent_id: string;
            readonly guardian_id: string;
        };
        readonly RemoveMedia: {
            readonly media_id: string;
        };
        /** @description Forgets a card, here and at Stripe. */
        readonly RemoveMyCard: {
            readonly card_id: string;
        };
        /** @description Forgets the address for good. */
        readonly RemoveMyPlace: {
            readonly client_place_id: string;
        };
        readonly RemovePasskey: {
            readonly credential_id: string;
        };
        readonly RemoveProgram: {
            readonly client_id: string;
        };
        readonly RemoveSignInProvider: {
            readonly provider: components["schemas"]["Provider"];
        };
        readonly RemoveSite: {
            readonly site_id: string;
        };
        readonly RemoveTimeLine: {
            readonly time_line_id: string;
        };
        readonly RenameClientLevel: {
            readonly client_level_id: string;
            readonly name: string;
        };
        readonly RenewRecoveryCodes: Record<string, never>;
        /**
         * @description Brings the next token. The browser adds what it needs, if the page asks with
         *     `credentials: 'include'`.
         */
        readonly RenewSiteSession: Record<string, never>;
        /** @description The days of a series. */
        readonly Repeats: {
            readonly days: readonly components["schemas"]["Day"][];
            /**
             * Format: uint8
             * @description 1 is every week, 2 is every second week.
             */
            readonly every_weeks: number;
            /**
             * @description The last day it can be held. Without one, it goes on until someone ends it.
             * @default null
             */
            readonly until: string | null;
        };
        readonly RequestAnswer: {
            readonly instructor_id: string;
            readonly starts_at: string;
            /** @constant */
            readonly type: "offer";
        } | {
            /** @constant */
            readonly type: "decline";
        };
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
            readonly client_place_id: string | null;
            /**
             * @description Nothing means anyone.
             * @default null
             */
            readonly instructor_id: string | null;
            /**
             * @description Such as "Tuesday mornings are best".
             * @default
             */
            readonly message: string;
            /**
             * @description Someone the caller looks after. Without it, the caller.
             * @default null
             */
            readonly person_id: string | null;
            readonly studio_id: string;
            /**
             * @description When it could begin. Without any, the message must say it.
             * @default []
             */
            readonly times: readonly string[];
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
        readonly RestorePerson: {
            readonly person_id: string;
        };
        readonly ResultCounts: {
            /**
             * Format: uint32
             * @description Places that clients booked themselves within 30 days after they came from it, and have not
             *     cancelled.
             */
            readonly bookings: number;
            /**
             * Format: uint32
             * @description Of these sales, how many were the first thing that a client bought.
             */
            readonly new_clients: number;
            /**
             * Format: uint32
             * @description In the studios where the caller does marketing: what they bought within 30 days after they came from it, and every sale with a discount code
             *     of the plan. A later period of a membership is no new sale.
             */
            readonly sales: number;
            /**
             * Format: uint32
             * @description New accounts of people who came from it.
             */
            readonly sign_ups: number;
            /**
             * Format: uint32
             * @description How often its short links were opened, by people and by programs that look ahead.
             */
            readonly visits: number;
        };
        /** @description Goes on billing after it stood still. The periods that are over are not charged. */
        readonly ResumeBilling: {
            readonly membership_id: string;
        };
        readonly ReturnPlace: {
            readonly host: string;
            /** @constant */
            readonly type: "site";
        } | {
            /** @constant */
            readonly type: "this_computer";
        } | {
            readonly scheme: string;
            /** @constant */
            readonly type: "app";
        };
        /**
         * @description Whether a colleague has to look at a task before it is done.
         * @enum {string}
         */
        readonly Review: "needed" | "not_needed";
        /** @enum {string} */
        readonly Role: "owner" | "admin" | "manager" | "front_desk" | "instructor" | "bookkeeper" | "marketer";
        /** @description One of the roles that every company has, or one that this company made. */
        readonly RoleChoice: {
            readonly role: components["schemas"]["Role"];
            /** @constant */
            readonly type: "named";
        } | {
            readonly custom_role_id: string;
            /** @constant */
            readonly type: "custom";
        };
        readonly RoleCreated: {
            readonly custom_role_id: string;
        };
        readonly RoleGiven: {
            readonly role_grant_id: string;
        };
        readonly Roles: {
            /** @description What a role of the company can hold. The rest is only for owners and admins. */
            readonly can_pick: readonly components["schemas"]["Permission"][];
            /** @description Those that this company made. */
            readonly custom: readonly components["schemas"]["CustomRoleInfo"][];
            /** @description Those that every company has. They cannot be changed. */
            readonly named: readonly components["schemas"]["NamedRole"][];
        };
        readonly RoomCreated: {
            readonly room_id: string;
        };
        readonly RoomInfo: {
            /** Format: uint32 */
            readonly capacity: number;
            readonly location_id: string;
            readonly name: string;
            readonly room_id: string;
            /**
             * Format: uint32
             * @description To send with its next change.
             */
            readonly version: number;
        };
        readonly Roster: {
            /** @description Whether people can be checked in now. */
            readonly check_in_open: boolean;
            /** @description By family name. Those who wait stand last, in the order of the line. */
            readonly items: readonly components["schemas"]["RosterLine"][];
        };
        readonly RosterLine: {
            readonly attendance: components["schemas"]["Attendance"];
            readonly booking_id: string;
            readonly family_name: string;
            /** @description They have been to nothing here before. */
            readonly first_visit: boolean;
            /** @description They have yet to fill in a form, such as the waiver. Said of nobody once the session is over. */
            readonly form_missing: boolean;
            readonly given_name: string;
            /** @description Set while a visit of a standing time is not due yet: from then on it is taken from a pass. */
            readonly paid_from?: string | null;
            readonly payment: components["schemas"]["Payment"];
            readonly person_id: string;
            readonly state: components["schemas"]["BookingState"];
        };
        /** @description Every rule of a studio about bookings. */
        readonly RuleSet: {
            /**
             * Format: uint32
             * @description How many minutes before the start one can still cancel for free.
             */
            readonly cancel_minutes: number;
            /**
             * Format: uint32
             * @description How many minutes before the start booking closes.
             */
            readonly closes_minutes: number;
            /**
             * Format: uint16
             * @description Days added to a pass that ends within a week, when the studio cancels a session.
             */
            readonly extra_days: number;
            readonly late_cancel: components["schemas"]["LateRule"];
            readonly no_show: components["schemas"]["MissedRule"];
            /**
             * Format: uint32
             * @description How long an offered place is kept.
             */
            readonly offer_minutes: number;
            /**
             * Format: uint16
             * @description How many days before the start booking opens.
             */
            readonly opens_days: number;
            /**
             * Format: uint32
             * @description In these last minutes nobody is moved up from the waitlist.
             */
            readonly quiet_minutes: number;
            /**
             * Format: uint16
             * @description How many hours before the start clients are reminded by email, unless they chose for
             *     themselves. 0 is never.
             * @default 24
             */
            readonly remind_hours: number;
            readonly waitlist: components["schemas"]["WaitlistRule"];
            /**
             * Format: uint16
             * @description How many can wait for one session.
             */
            readonly waitlist_most: number;
            readonly without_pass: components["schemas"]["WithoutPass"];
        };
        readonly RunState: ("open" | "cancelled" | "finished") | "draft";
        /** @description Off the whole sale, before tax that is added. */
        readonly SaleDiscount: {
            /** Format: uint16 */
            readonly bps: number;
            /** @constant */
            readonly type: "percent";
        } | {
            /** @description Whole cents: 1999 is 19.99 */
            readonly amount: number;
            /** @constant */
            readonly type: "amount";
        } | {
            readonly code: string;
            /** @constant */
            readonly type: "code";
        };
        readonly SaleLine: {
            /**
             * @description Of a gift card, whose buyer chooses it. Anything else has its price.
             * @default null
             */
            readonly amount: number | null;
            /**
             * @description Who gets the pass. The buyer, if nobody is named.
             * @default null
             */
            readonly for_person_id: string | null;
            readonly product_id: string;
            /**
             * Format: uint32
             * @default 1
             */
            readonly quantity: number;
        };
        readonly SaveCardForm: {
            /** @description Opens the form. */
            readonly client_secret: string;
            /** @description Names the studio's account to Stripe. */
            readonly public_key: string;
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
        readonly SavedCards: {
            /** @description The newest first. */
            readonly items: readonly components["schemas"]["SavedCard"][];
        };
        /** @description Adds a line, or replaces one. A week that was sent has to be sent again after it. */
        readonly SaveTimeLine: {
            /** @description Whose card it is. Always named, because someone else may apply it when it was proposed. */
            readonly person_id: string;
            readonly plan: components["schemas"]["TimeLinePlan"];
            readonly studio_id: string;
            /**
             * @description Which one it replaces. Nothing means a new one.
             * @default null
             */
            readonly time_line_id: string | null;
        };
        readonly Schedule: {
            readonly items: readonly components["schemas"]["PublicSession"][];
            /** @description The studio's clock, which `day` and `time` are of. */
            readonly time_zone: string;
        };
        readonly ScheduleCampaign: {
            readonly campaign_id: string;
            /**
             * @description Within a year. If it is left out, it goes out at once.
             * @default null
             */
            readonly send_at: string | null;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly SecondProof: {
            readonly authenticator_data: string;
            readonly client_data: string;
            readonly credential_id: string;
            readonly signature: string;
            /** @constant */
            readonly type: "passkey";
        } | {
            readonly code: string;
            /** @constant */
            readonly type: "authenticator";
        } | {
            readonly code: string;
            /** @constant */
            readonly type: "recovery_code";
        };
        readonly SecondStep: {
            readonly challenge_id: string;
            /** @description What to ask the browser or phone for, if a passkey is one of the ways. */
            readonly passkey?: components["schemas"]["PasskeyAsk"] | null;
            /** @description Any one of these will do. */
            readonly ways: readonly components["schemas"]["SecondWay"][];
        };
        /** @enum {string} */
        readonly SecondWay: "passkey" | "authenticator" | "recovery_code";
        readonly Seller: {
            /** @description Three letters, such as `USD`. All that they sell is in it. */
            readonly currency: string;
            readonly merchant_id: string;
            readonly name: string;
            /** @description The clock that their prices and taxes begin and end by. */
            readonly time_zone: string;
        };
        readonly SendPostBack: {
            /** @description What should change. */
            readonly note: string;
            readonly post_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description Says that a week is complete. */
        readonly SendWeek: {
            readonly monday: string;
            /** @description Someone else, such as one who has left, only by those who look after the team. */
            readonly person_id: string;
            /**
             * @description Needed when the week is longer than the longest one should be.
             * @default
             */
            readonly reason: string;
            readonly studio_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly SeriesCreated: {
            readonly series_id: string;
            /**
             * Format: uint32
             * @description How many times are in the schedule now. More follow as time goes on.
             */
            readonly sessions: number;
        };
        readonly SeriesInfo: {
            readonly from: string;
            readonly plan: components["schemas"]["Plan"];
            readonly repeats: components["schemas"]["Repeats"];
            readonly series_id: string;
            readonly service_id: string;
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        readonly SeriesList: {
            readonly items: readonly components["schemas"]["SeriesInfo"][];
        };
        readonly ServiceCopy: {
            /** @default  */
            readonly description: string;
            readonly name: string;
            /**
             * @description One or two sentences for a list.
             * @default
             */
            readonly summary: string;
        };
        readonly ServiceCreated: {
            readonly service_id: string;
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
        readonly ServiceSecret: {
            readonly secret: string;
            /** @constant */
            readonly type: "text";
        } | {
            readonly key_id: string;
            /** @description The text of the `.p8` file. */
            readonly private_key: string;
            readonly team_id: string;
            /** @constant */
            readonly type: "apple_key";
        };
        readonly SessionCreated: {
            readonly session_id: string;
        };
        /** @description One place where the person is signed in. */
        readonly SessionInfo: {
            readonly client: components["schemas"]["Client"];
            readonly created_at: string;
            /** @description The one that asks. */
            readonly current: boolean;
            readonly last_seen_at: string;
            readonly proof: components["schemas"]["Proof"];
            readonly session_id: string;
        };
        readonly Sessions: {
            readonly items: readonly components["schemas"]["SessionInfo"][];
            /** @description Apart from those: the studio's websites. */
            readonly sites: readonly components["schemas"]["SiteSessionInfo"][];
        };
        readonly SessionState: ("open" | "cancelled" | "finished") | "draft";
        /** @description Replaces all hours of one person in one studio. */
        readonly SetBookableHours: {
            readonly hours: readonly components["schemas"]["OpenHours"][];
            readonly person_id: string;
            readonly studio_id: string;
            /**
             * Format: uint32
             * @description The `hours_version` as it was read. A change by someone else meanwhile is refused, not undone.
             */
            readonly version: number;
        };
        /** @description Replaces all of them. */
        readonly SetBookingRules: {
            readonly rules: components["schemas"]["RuleSet"];
            readonly studio_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description Says before which visits a form is asked. */
        readonly SetFormServices: {
            readonly asked_for: components["schemas"]["AskedFor"];
            readonly form_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        /** @description Lets one person look after another, such as a parent and a child, or changes what they may do. */
        readonly SetGuardian: {
            readonly can_book: boolean;
            readonly can_pay: boolean;
            readonly dependent_id: string;
            readonly guardian_id: string;
        };
        readonly SetHourLimits: {
            readonly limits: components["schemas"]["HourLimits"];
            readonly person_id: string;
            readonly studio_id: string;
        };
        /** @description Writes what clients see about someone who teaches. */
        readonly SetInstructor: {
            /** @description By language. It must have the company's own. */
            readonly copy: {
                readonly [key: string]: components["schemas"]["InstructorCopy"];
            };
            readonly person_id: string;
            /**
             * Format: uint32
             * @description The lower, the earlier in the list.
             */
            readonly position: number;
            readonly published: boolean;
        };
        readonly SetMyConsents: {
            /** @description Whether the studio may send news and offers by email. */
            readonly marketing_email: boolean;
        };
        readonly SetMyReminders: {
            /**
             * Format: uint16
             * @description 0 is never. If it is left out, the studio decides. A week at the most.
             * @default null
             */
            readonly hours_before: number | null;
            /**
             * @description Someone they look after. If it is left out, it is about the caller.
             * @default null
             */
            readonly person_id: string | null;
        };
        /** @description Another last day. A pass that has not started yet then starts today. */
        readonly SetPassEnd: {
            readonly pass_id: string;
            readonly until: string;
        };
        /** @description Replaces the password, or sets the first one. */
        readonly SetPassword: {
            /** @description Between 10 and 128 letters. No rules about signs, but not only digits. */
            readonly password: string;
        };
        readonly SetPayPeriod: {
            readonly period: components["schemas"]["PayPeriod"];
            readonly studio_id: string;
        };
        /** @description What the person said to someone who works there. Their own no can't be turned into a yes. */
        readonly SetPersonConsents: {
            readonly marketing_email: boolean;
            readonly person_id: string;
        };
        /** @description Sales with the code count for its plan from then on, also those of before. */
        readonly SetPlanOfCode: {
            readonly discount_id: string;
            /**
             * @description Nothing takes it out of its plan.
             * @default null
             */
            readonly plan_id: string | null;
        };
        /** @description Replaces all weekly times of a channel. Posts that are planned keep theirs. */
        readonly SetPostingTimes: {
            readonly channel_id: string;
            readonly posting_times: readonly components["schemas"]["PostingTime"][];
            /**
             * Format: uint32
             * @description Of the channel, as it was read.
             */
            readonly version: number;
        };
        /**
         * @description Adds a price. A buyer always gets the lowest one that is for them. A price without an end takes
         *     the place of the one before it for the same people. One with an end stands beside it, so it can
         *     only make something cheaper for a while.
         */
        readonly SetPrice: {
            /** @description Whole cents: 1999 is 19.99 */
            readonly amount: number;
            readonly audience: components["schemas"]["Audience"];
            /**
             * @description Nothing means now.
             * @default null
             */
            readonly from: string | null;
            /**
             * @description Such as "Opening week".
             * @default
             */
            readonly label: string;
            readonly product_id: string;
            /**
             * @description The first moment it no longer holds.
             * @default null
             */
            readonly until: string | null;
        };
        /** @description Turns a service on, or changes our name and secret there. */
        readonly SetSignInProvider: {
            readonly client_id: string;
            readonly provider: components["schemas"]["Provider"];
            readonly secret: components["schemas"]["ServiceSecret"];
        };
        /** @description Replaces how one person wants to be booked. It counts in every studio. */
        readonly SetTimeRules: {
            readonly person_id: string;
            readonly rules: components["schemas"]["TimeRules"];
            readonly studio_id: string;
            /**
             * Format: uint32
             * @description The `rules_version` as it was read.
             */
            readonly version: number;
        };
        /** @description How long the way to a client takes, from now on. What is booked keeps the time it has. */
        readonly SetTravelTime: {
            readonly client_place_id: string;
            readonly studio_id: string;
            /** Format: uint16 */
            readonly travel_minutes: number;
        };
        /** @description Everything a new instance needs to know. All of it can be changed later. */
        readonly SetUp: {
            /** @description The code the installer showed. */
            readonly code: string;
            readonly company_name: string;
            /** @description Three letters, such as `USD`. */
            readonly currency: string;
            /** @description Such as `en` or `es-US`. */
            readonly language: string;
            readonly owner: components["schemas"]["Owner"];
            /** @description The first studio. Without a name it is called as the company is. */
            readonly studio_name?: string | null;
            readonly studio_style: components["schemas"]["StudioStyle"];
            /** @description By its IANA name, such as `America/New_York`. */
            readonly time_zone: string;
        };
        /**
         * @description Replaces the rows of the board and the kinds of task, for all studios. One that is left out is put
         *     away: open tasks in that row go into none, and open tasks of that kind keep its minutes.
         */
        readonly SetUpBoard: {
            readonly kinds: readonly components["schemas"]["KindPlan"][];
            readonly lanes: readonly components["schemas"]["LanePlan"][];
            /**
             * Format: uint32
             * @description That of the board.
             */
            readonly version: number;
        };
        readonly ShortLinkInfo: {
            /**
             * Format: uint32
             * @description How often it was opened, by people and by programs that look ahead.
             */
            readonly clicks: number;
            readonly code: string;
            /** @description The discount code that it brings along. */
            readonly discount_code?: string | null;
            /** @description What to copy. */
            readonly link: string;
            readonly medium: string;
            readonly plan_id?: string | null;
            readonly source: string;
            readonly target: string;
        };
        readonly ShortLinks: {
            readonly items: readonly components["schemas"]["ShortLinkInfo"][];
        };
        /** @description Whether those who filled in an earlier edition do it again. */
        readonly SignAgain: "everyone" | "nobody";
        readonly SignedForm: {
            /** @description If not, it is over, or there is a newer edition that everyone signs again. */
            readonly counts: boolean;
            readonly expires_at?: string | null;
            readonly form_answer_id: string;
            readonly form_id: string;
            readonly kind: components["schemas"]["FormKind"];
            /** @description On paper, which staff saw. */
            readonly on_paper: boolean;
            readonly signed_at: string;
            /** @description By language. */
            readonly title: {
                readonly [key: string]: string;
            };
        };
        readonly SignedIn: {
            /** @description Someone new, whose name is not known yet. */
            readonly needs_name: boolean;
            readonly person_id: string;
            /** @description For phones, to send as `Authorization: Bearer`. A browser gets a cookie in its place. */
            readonly token?: string | null;
        };
        readonly SignedInOnSite: {
            readonly ends_at: string;
            /** @description We have no name yet. Ask for it, and send it to `/me/update`. */
            readonly new_here: boolean;
            /** @description Whether another one can be had after that, without asking the visitor. */
            readonly renews: boolean;
            /** @description To send as `Authorization: Bearer`. Keep it in `sessionStorage`, never in an address. */
            readonly token: string;
        };
        /** @description Fills in a form for the caller, or for someone they look after. */
        readonly SignForm: {
            /** @default {} */
            readonly answers: components["schemas"]["Answers"];
            /**
             * Format: uint32
             * @description The one they read.
             */
            readonly edition: number;
            readonly form_id: string;
            /** @default null */
            readonly person_id: string | null;
            /**
             * @description The full name of whoever signs. A waiver needs it.
             * @default
             */
            readonly signed_name: string;
        };
        /** @description What a right first step leads to. */
        readonly SignInAnswer: (components["schemas"]["SignedIn"] & {
            /** @constant */
            readonly type: "signed_in";
        }) | (components["schemas"]["SecondStep"] & {
            /** @constant */
            readonly type: "second_step";
        });
        readonly SignInProviders: {
            /** @description Every service there could be. */
            readonly items: readonly components["schemas"]["ProviderInfo"][];
        };
        readonly SignOut: Record<string, never>;
        /** @description What the studio lets visitors do on the website itself. The rest happens on our pages. */
        readonly SiteAllows: {
            /** @description Buy there. It needs the sign-in. */
            readonly payment: boolean;
            /** @description Sign in there, see their own classes and passes, and book. */
            readonly sign_in: boolean;
        };
        readonly SiteCreated: {
            readonly site_id: string;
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
        readonly SiteInfo: {
            readonly allows: components["schemas"]["SiteAllows"];
            readonly name: string;
            readonly origins: readonly components["schemas"]["SiteOrigin"][];
            readonly returns: readonly string[];
            readonly site_id: string;
            readonly studio_id?: string | null;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly SiteOrigin: {
            /**
             * @description Visitors stay signed in for weeks there, because this instance is under the same name. If
             *     not, their sign-in lasts for a day at most.
             */
            readonly keeps_sign_in: boolean;
            readonly origin: string;
        };
        readonly Sites: {
            readonly items: readonly components["schemas"]["SiteInfo"][];
        };
        /** @description One website where the person is signed in. */
        readonly SiteSessionInfo: {
            readonly created_at: string;
            /** @description Unless it is used again before. */
            readonly expires_at: string;
            /** @description Such as `www.example.com`. */
            readonly host: string;
            readonly site_session_id: string;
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
        readonly SiteSignInAllowed: {
            /** @description Where the browser goes now. */
            readonly address: string;
        };
        readonly SiteSignInAsked: {
            /** @description Such as `www.example.com`. */
            readonly host: string;
            /** @description What the studio calls the website. */
            readonly name: string;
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
        readonly SourceResult: {
            readonly counts: components["schemas"]["ResultCounts"];
            /** @description One for each currency. */
            readonly income: readonly components["schemas"]["Income"][];
            readonly medium: string;
            /**
             * @description Where the links stand. `code`, also as `medium`, for a sale with a discount code of the plan to
             *     someone who did not come from one of its links.
             */
            readonly source: string;
        };
        readonly Staff: {
            readonly items: readonly components["schemas"]["StaffLine"][];
        };
        readonly StaffLine: {
            /** @description What clients see. Missing until someone writes it. */
            readonly copy?: {
                readonly [key: string]: components["schemas"]["InstructorCopy"];
            } | null;
            readonly family_name: string;
            readonly given_name: string;
            readonly person_id: string;
            /** Format: uint32 */
            readonly position: number;
            /** @description Clients see them. */
            readonly published: boolean;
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
        readonly StandingTimeStarted: {
            /** @description Days of the next four months on which it cannot be, because something else is planned. */
            readonly not_free: readonly string[];
            /**
             * Format: uint32
             * @description How many are booked already. More follow four weeks ahead.
             */
            readonly sessions: number;
            readonly standing_id: string;
        };
        readonly StartAuthenticator: Record<string, never>;
        /** @description Works out what the caller has to pay, and begins a payment for it. It holds for half an hour. */
        readonly StartCheckout: {
            /**
             * @description A place that is kept for the caller, or for someone they look after. One of the lines has to
             *     give a pass for it. Once the order is paid, the pass is used and the place is booked.
             * @default null
             */
            readonly booking_id: string | null;
            /**
             * @description A discount code of the studio.
             * @default null
             */
            readonly code: string | null;
            /** @description Empty only for a private session whose time is kept: `booking_id` then says what is due. */
            readonly lines: readonly components["schemas"]["SaleLine"][];
            /**
             * @description From a website only: up to 10 short texts of its own, such as a campaign. They come back
             *     with the order, and nothing here acts on them. Nothing personal belongs in them.
             * @default {}
             */
            readonly site_data: {
                readonly [key: string]: string;
            };
            readonly studio_id: string;
            /**
             * @description Pay with the caller's credit first, as far as it goes. Not for a membership, which needs a
             *     card.
             * @default false
             */
            readonly use_credit: boolean;
        };
        readonly StartClip: {
            /**
             * Format: uint32
             * @description How long the whole file is.
             */
            readonly bytes: number;
            readonly title: string;
        };
        /** @description Asks someone who is signed in for their second factor again, before a serious step. */
        readonly StartConfirm: Record<string, never>;
        readonly StartEmailSignIn: {
            readonly email: string;
            /** @description For the email, such as `es`. Without it, the company's language is used. */
            readonly language?: string | null;
        };
        readonly StartExperiment: {
            readonly experiment_id: string;
            /** Format: uint32 */
            readonly version: number;
        };
        readonly StartOutsideSignIn: {
            readonly provider: components["schemas"]["Provider"];
        };
        readonly StartPasskey: Record<string, never>;
        readonly StartPasskeySignIn: Record<string, never>;
        /** @description Works out what someone has to pay, and holds that for half an hour. */
        readonly StartSale: {
            /**
             * @description Nothing for someone who does not say who they are.
             * @default null
             */
            readonly buyer_id: string | null;
            /** @default null */
            readonly discount: components["schemas"]["SaleDiscount"] | null;
            readonly lines: readonly components["schemas"]["SaleLine"][];
            readonly studio_id: string;
            /**
             * @description Whole cents: 1999 is 19.99
             * @default 0
             */
            readonly tip: number;
        };
        /** @description Sends a code to an email address. It opens this website only. */
        readonly StartSiteSignIn: {
            readonly email: string;
            /**
             * @description Of the email with the code. Without one, that of the company.
             * @default null
             */
            readonly language: string | null;
        };
        readonly StartsOn: "purchase" | "first_use";
        /**
         * @description Gives a client the same time every week, or every few weeks. Each session can be moved or
         *     cancelled without touching the others.
         */
        readonly StartStandingTime: {
            readonly appointment_option_id: string;
            /**
             * @description Where, if the option is held at the client's place. One of the client's own places.
             * @default null
             */
            readonly client_place_id: string | null;
            /**
             * Format: uint8
             * @description 1 is every week.
             */
            readonly every_weeks: number;
            /** @description The first day, such as `2027-01-05`. It also says which day of the week it is. */
            readonly from: string;
            readonly instructor_id: string;
            readonly person_id: string;
            readonly studio_id: string;
            /** @description On the studio's clock, such as `09:30`. */
            readonly time: string;
            /**
             * @description The last day it can be. Nothing means until someone ends it.
             * @default null
             */
            readonly until: string | null;
        };
        readonly StatementLine: {
            /** @description Such as `revenue_classes` or `deferred_revenue`. */
            readonly account: string;
            /** @description Income and debts are above zero. */
            readonly amount: number;
            readonly group: components["schemas"]["Group"];
            /** @description Another merchant of the franchise, when this is owed by it, or to it when below zero. */
            readonly other_merchant_id?: string | null;
        };
        /** @description Ends all grants at once. */
        readonly StopAgents: {
            /** @description Those of everyone, not only one's own. */
            readonly everyone: boolean;
        };
        readonly StopMarketing: {
            /** @description From the link at the end of the email. */
            readonly token: string;
        };
        readonly StudioCreated: {
            readonly studio_id: string;
        };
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
        readonly StudioPlaces: {
            readonly rooms: readonly components["schemas"]["RoomInfo"][];
            readonly state: components["schemas"]["StudioState"];
            readonly studio: components["schemas"]["StudioInfo"];
            /**
             * Format: uint32
             * @description To send with the next change of the studio.
             */
            readonly version: number;
        };
        /** @description The studios that are open, for everyone. */
        readonly Studios: {
            readonly items: readonly components["schemas"]["StudioInfo"][];
        };
        readonly StudioState: "open" | "setup" | "closed";
        /**
         * @description How a studio works most of the time. It decides what the first screens show, never what can be
         *     done.
         */
        readonly StudioStyle: "both" | "classes" | "private";
        readonly TableThenAndNow: {
            /** Format: uint64 */
            readonly rows_now: number;
            /** Format: uint64 */
            readonly rows_then: number;
            /** @description Such as `people`. */
            readonly table: string;
        };
        readonly TagCreated: {
            readonly tag_id: string;
        };
        readonly TagInfo: {
            /** @description Such as `#336699`. */
            readonly color: string;
            readonly name: string;
            readonly tag_id: string;
        };
        readonly TagPerson: {
            readonly person_id: string;
            readonly tag_id: string;
        };
        readonly Tags: {
            readonly items: readonly components["schemas"]["TagInfo"][];
        };
        readonly TakeRole: {
            readonly role_grant_id: string;
        };
        readonly TaskCreated: {
            readonly task_id: string;
        };
        readonly TaskDetail: {
            /** @description The oldest first. */
            readonly log: readonly components["schemas"]["TaskLogLine"][];
            readonly studio_id: string;
            readonly task: components["schemas"]["TaskInfo"];
        };
        readonly TaskInfo: {
            /** @description When it was finished or given up. */
            readonly closed_at?: string | null;
            /** Format: uint32 */
            readonly comments: number;
            /** @description The name of who does it, also of someone who has left. */
            readonly person?: string | null;
            readonly plan: components["schemas"]["TaskPlan"];
            /**
             * Format: uint16
             * @description What it is planned to take: its own minutes, or what its kind usually takes.
             */
            readonly planned_minutes?: number | null;
            /**
             * Format: uint32
             * @description What it took so far, as people wrote it on their time cards.
             */
            readonly spent_minutes: number;
            readonly state: components["schemas"]["TaskState"];
            readonly task_id: string;
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        readonly TaskLogKind: ("comment" | "made" | "state" | "title" | "lane" | "kind" | "project" | "person" | "priority" | "review" | "starts_on" | "due_on" | "minutes") | "notes";
        readonly TaskLogLine: {
            readonly at: string;
            /** @description A program did it for them. */
            readonly by_program: boolean;
            /** @description What it became, or the words of a comment. */
            readonly is_now?: string | null;
            /** @description Who did it. */
            readonly person: string;
            /** @description What it was before. Of a lane, a kind, a project or a person, this is the name. */
            readonly was?: string | null;
            readonly what: components["schemas"]["TaskLogKind"];
        };
        readonly TaskPerson: {
            readonly name: string;
            readonly person_id: string;
        };
        readonly TaskPlan: {
            /** @default null */
            readonly due_on: string | null;
            /**
             * Format: uint16
             * @description What it is planned to take. Nothing means what its kind usually takes.
             * @default null
             */
            readonly minutes: number | null;
            /** @default  */
            readonly notes: string;
            /**
             * @description Who does it. Nothing means nobody yet.
             * @default null
             */
            readonly person_id: string | null;
            readonly priority: components["schemas"]["Priority"];
            /** @default null */
            readonly project_id: string | null;
            /** @description Where it is needed, only someone who may look over the work of others can finish the task. */
            readonly review: components["schemas"]["Review"];
            /** @default null */
            readonly starts_on: string | null;
            /** @default null */
            readonly task_kind_id: string | null;
            /**
             * @description In which row of the board. A task may be in none.
             * @default null
             */
            readonly task_lane_id: string | null;
            readonly title: string;
        };
        readonly TaskState: ("todo" | "in_progress" | "in_review" | "done") | "backlog" | "cancelled";
        readonly TaskToChoose: {
            /** @description It is one of the person's own. */
            readonly is_own: boolean;
            readonly task_id: string;
            readonly title: string;
        };
        /** @description How prices are shown. It is one choice for each merchant. */
        readonly TaxMode: "none" | "exclusive" | "inclusive";
        readonly TaxRateAdded: {
            readonly tax_rate_id: string;
        };
        readonly TaxRateInfo: {
            readonly from: string;
            readonly merchant_id: string;
            readonly name: string;
            /**
             * Format: uint32
             * @description In millionths: 8.875% is 88750.
             */
            readonly rate_millionths: number;
            readonly tax_rate_id: string;
            /** @description The last day it holds. */
            readonly until?: string | null;
        };
        readonly TaxRates: {
            readonly items: readonly components["schemas"]["TaxRateInfo"][];
        };
        readonly Team: {
            readonly items: readonly components["schemas"]["TeamMember"][];
        };
        readonly TeamMember: {
            readonly family_name: string;
            readonly given_name: string;
            readonly person_id: string;
            /** @description Their powers add up. */
            readonly roles: readonly components["schemas"]["GivenRole"][];
        };
        /** @description How money comes in. */
        readonly Tender: ("card" | "cash" | "check" | "gift_card" | "credit") | "bank" | "external";
        readonly TextLimit: {
            readonly counting: components["schemas"]["Counting"];
            /** Format: uint32 */
            readonly most: number;
        };
        readonly TimeCard: {
            /** @description The classes this person gives that week. They count for the limit, and are paid by themselves. */
            readonly classes: readonly components["schemas"]["ClassGiven"][];
            /**
             * Format: uint32
             * @description What is left of the person's open tasks that are due by the end of that week.
             */
            readonly left_minutes: number;
            readonly limits: components["schemas"]["HourLimits"];
            /** @description By day, in the order they were written. */
            readonly lines: readonly components["schemas"]["TimeLineInfo"][];
            readonly monday: string;
            readonly person: string;
            readonly person_id: string;
            /** @description What this person finished that week, with no time on it yet. */
            readonly suggestions: readonly components["schemas"]["TimeSuggestion"][];
            /**
             * @description What time can be written for: the open tasks of the studio, and those that were finished in the
             *     last two weeks.
             */
            readonly tasks: readonly components["schemas"]["TaskToChoose"][];
            /** @description The day it is in the studio. */
            readonly today: string;
            readonly week: components["schemas"]["WeekInfo"];
        };
        readonly TimeCards: {
            readonly items: readonly components["schemas"]["TimeCardSum"][];
            readonly monday: string;
            /** @description How often the studio pays, if someone said it. */
            readonly pay_period?: components["schemas"]["PayPeriod"] | null;
            readonly today: string;
            /** @description Those of any week that wait for a yes. */
            readonly waiting: readonly components["schemas"]["WaitingWeek"][];
        };
        readonly TimeCardSum: {
            /** Format: uint32 */
            readonly class_minutes: number;
            readonly limits: components["schemas"]["HourLimits"];
            readonly person: string;
            readonly person_id: string;
            readonly week: components["schemas"]["WeekInfo"];
            /** Format: uint32 */
            readonly written_minutes: number;
        };
        readonly TimeLineInfo: {
            readonly plan: components["schemas"]["TimeLinePlan"];
            /** @description The title of the task. */
            readonly task?: string | null;
            readonly time_line_id: string;
            /** @description Who wrote it, where that was someone else. */
            readonly written_by?: string | null;
        };
        readonly TimeLinePlan: {
            /** @description Not one that is still to come. */
            readonly day: string;
            /**
             * Format: uint16
             * @description In steps of 15.
             */
            readonly minutes: number;
            /** @default  */
            readonly note: string;
            /**
             * @description Nothing means something else, which the note then has to say.
             * @default null
             */
            readonly task_id: string | null;
        };
        readonly TimeLineSaved: {
            readonly time_line_id: string;
        };
        /** @description How one person wants to be booked. */
        readonly TimeRules: {
            /**
             * Format: uint16
             * @description How far ahead it can be booked.
             */
            readonly days_ahead: number;
            /**
             * Format: uint16
             * @description Free time between any two things.
             */
            readonly gap_minutes: number;
            /**
             * Format: uint16
             * @description Private sessions on one day. Nothing means as many as fit.
             */
            readonly most_a_day?: number | null;
            readonly new_clients: components["schemas"]["NewClients"];
            /**
             * Format: uint32
             * @description How long before the start it can still be booked.
             */
            readonly notice_minutes: number;
            /**
             * Format: uint16
             * @description 5, 10, 15, 20, 30 or 60.
             */
            readonly start_every_minutes: number;
        };
        readonly TimeSuggestion: {
            /** @description The day it was finished. */
            readonly day: string;
            /**
             * Format: uint16
             * @description What was planned, in whole steps.
             */
            readonly minutes?: number | null;
            readonly task_id: string;
            readonly title: string;
        };
        readonly TitleRule: "none" | {
            readonly optional: components["schemas"]["TextLimit"];
        } | {
            readonly needed: components["schemas"]["TextLimit"];
        };
        readonly TravelTimeSet: {
            /** @description Days of the next four months on which a standing time there cannot be. */
            readonly not_free: readonly string[];
        };
        /** @description A restore in an empty database of its own. The company's own data stays as it is. */
        readonly TrialState: "different" | "asked" | "equal";
        /** @description Restores a backup in an empty database of its own, to see that it works. */
        readonly TryBackup: {
            readonly backup_id: string;
        };
        readonly UndoCheckIn: {
            readonly booking_id: string;
            readonly studio_id: string;
        };
        /** @description Ends a freeze today, or calls off one that is planned. */
        readonly UnfreezeMembership: {
            readonly membership_id: string;
        };
        /** @description The same, by the member. */
        readonly UnfreezeMyMembership: {
            readonly membership_id: string;
        };
        /** @description It can be used again, and lasts longer by the days it was frozen. */
        readonly UnfreezePass: {
            readonly pass_id: string;
        };
        readonly UntagPerson: {
            readonly person_id: string;
            readonly tag_id: string;
        };
        readonly UnusedMoney: {
            readonly items: readonly components["schemas"]["UnusedPayment"][];
        };
        readonly UnusedPayment: {
            /** @description Whole cents: 1999 is 19.99 */
            readonly amount: number;
            readonly order: components["schemas"]["OrderInfo"];
            readonly payment_id: string;
            readonly since: string;
            /** @description Of the last try. */
            readonly state: components["schemas"]["RefundState"];
        };
        readonly UpdateMe: {
            /** @description May be empty. */
            readonly family_name: string;
            readonly given_name: string;
        };
        /** @description Turns a gift card into the caller's credit, once and as a whole. */
        readonly UseGiftCard: {
            /** @description Dashes, spaces and small letters do not matter. */
            readonly code: string;
        };
        /** @description Turns a gift card into the credit of a client at the desk. */
        readonly UseGiftCardForClient: {
            readonly code: string;
            readonly person_id: string;
            readonly studio_id: string;
        };
        /** @description From now on memberships are charged to this card. */
        readonly UseMyCard: {
            readonly card_id: string;
        };
        /** @description Pays a booking that is still open with a pass of the client. */
        readonly UsePass: {
            readonly booking_id: string;
            /**
             * @description Without it, the best one: for this course, of a membership, then the first to end.
             * @default null
             */
            readonly pass_id: string | null;
            readonly studio_id: string;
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
        readonly VersionChance: {
            /**
             * Format: uint16
             * @description That this version is the best of all, in hundredths of a percent.
             */
            readonly best_bps: number;
            readonly version_id: string;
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
            readonly button: string;
            /** @default  */
            readonly heading: string;
            /**
             * @description Where the button leads, beginning with `https://`.
             * @default null
             */
            readonly link: string | null;
            /** @default  */
            readonly text: string;
        };
        readonly VersionDraft: {
            /**
             * @default {
             *       "button": "",
             *       "heading": "",
             *       "link": null,
             *       "text": ""
             *     }
             */
            readonly content: components["schemas"]["VersionContent"];
            /** @description What is there today. Exactly one version is, and it is shown whenever something is wrong. */
            readonly is_present: boolean;
            readonly name: string;
            /**
             * Format: uint16
             * @description The part of the visitors who see it, in hundredths of a percent. At least 1,000.
             */
            readonly share_bps: number;
        };
        readonly VersionInfo: {
            readonly content: components["schemas"]["VersionContent"];
            /**
             * Format: uint32
             * @description How many of them reached the goal in time.
             */
            readonly goals: number;
            readonly is_present: boolean;
            readonly name: string;
            /**
             * Format: uint32
             * @description Visitors who had it on their screen.
             */
            readonly seen: number;
            /** Format: uint16 */
            readonly share_bps: number;
            readonly version_id: string;
        };
        readonly Visit: {
            /** @description Set for a private session. */
            readonly appointment_option_id?: string | null;
            readonly attendance: components["schemas"]["Attendance"];
            readonly booking_id: string;
            /** @description It is a private session that the client can still take to another free time. */
            readonly can_move: boolean;
            readonly cancel_until: string;
            /** @description Set when it is at the client's place. */
            readonly client_place_id?: string | null;
            /** @description Who it is with, if the company shows them. */
            readonly instructor_id?: string | null;
            readonly kept_until?: string | null;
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
        readonly VisitAddress: {
            readonly address: string;
            readonly label: string;
        };
        readonly WaitingWeek: {
            readonly monday: string;
            readonly person: string;
            readonly person_id: string;
            readonly sent_at: string;
        };
        readonly WaitlistRule: "off" | "book_them" | "ask_them";
        /** @description Lets go of a period that nobody paid. */
        readonly WaivePeriod: {
            readonly order_id: string;
        };
        /** @description How a client gets a time. */
        readonly Way: "at_once" | "ask_first" | "staff_only";
        readonly WeekInfo: {
            /** @description Who approved it, or gave it back. */
            readonly decided_by?: string | null;
            /** @description Why it is longer than the longest week should be. */
            readonly reason?: string | null;
            /** @description Why a manager gave it back. */
            readonly returned_because?: string | null;
            readonly state: components["schemas"]["WeekState"];
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        readonly WeekState: "open" | "sent" | "approved";
        readonly When: {
            readonly day: string;
            readonly ends_at: string;
            readonly starts_at: string;
            /** @description Such as `09:30`. */
            readonly time: string;
        };
        /** @description What staff want when there is no place left. */
        readonly WhenFull: ("refuse" | "wait") | "add_place";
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
    readonly allow_agent: {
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
                 *       "asked": {
                 *         "client_id": "apc_00000000010000000000000000",
                 *         "code_challenge": "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM",
                 *         "code_challenge_method": "S256",
                 *         "redirect_uri": "http://127.0.0.1:4711/back",
                 *         "resource": null,
                 *         "response_type": "code",
                 *         "scope": "read_studio draft",
                 *         "state": "abc"
                 *       },
                 *       "days": 90,
                 *       "scopes": [
                 *         "read_studio",
                 *         "draft"
                 *       ]
                 *     }
                 */
                readonly "application/json": components["schemas"]["AllowAgent"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AgentAllowed"];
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
    readonly get_access_asked: {
        readonly parameters: {
            readonly query: {
                readonly client_id: string;
                readonly code_challenge?: string | null;
                readonly code_challenge_method?: string | null;
                readonly redirect_uri: string;
                readonly resource?: string | null;
                readonly response_type?: string | null;
                readonly scope?: string | null;
                readonly state?: string | null;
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
                    readonly "application/json": components["schemas"]["AccessAsked"];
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
    readonly list_grants: {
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
                    readonly "application/json": components["schemas"]["Grants"];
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
    readonly end_grant: {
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
                 *       "api_grant_id": "grt_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["EndGrant"];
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
    readonly stop_agents: {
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
                 *       "everyone": false
                 *     }
                 */
                readonly "application/json": components["schemas"]["StopAgents"];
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
    readonly create_api_key: {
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
                 *       "days": 365,
                 *       "name": "Our own website",
                 *       "scopes": [
                 *         "read_public"
                 *       ]
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateApiKey"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ApiKeyMade"];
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
    readonly list_programs: {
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
                    readonly "application/json": components["schemas"]["Programs"];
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
    readonly add_program: {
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
                 *       "name": "Our assistant",
                 *       "redirect_uris": [
                 *         "https://assistant.example/back"
                 *       ]
                 *     }
                 */
                readonly "application/json": components["schemas"]["AddProgram"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ProgramInfo"];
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
    readonly remove_program: {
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
                 *       "client_id": "apc_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RemoveProgram"];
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
    readonly get_visit_address: {
        readonly parameters: {
            readonly query: {
                readonly session_id: string;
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
                    readonly "application/json": components["schemas"]["VisitAddress"];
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
    readonly book_appointment_for_client: {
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
                 *       "instructor_id": "per_00000000010000000000000000",
                 *       "pass_id": null,
                 *       "pays_at_desk": false,
                 *       "person_id": "per_00000000010000000000000000",
                 *       "starts_at": "2027-01-05T15:00:00Z",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["BookAppointmentForClient"];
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
    readonly get_bookable_hours: {
        readonly parameters: {
            readonly query: {
                readonly person_id: string;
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
                    readonly "application/json": components["schemas"]["BookableHours"];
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
    readonly set_bookable_hours: {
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
                 *       "hours": [
                 *         {
                 *           "from": "09:00",
                 *           "on": {
                 *             "type": "every",
                 *             "weekday": "tuesday"
                 *           },
                 *           "open": true,
                 *           "until": "17:00"
                 *         }
                 *       ],
                 *       "person_id": "per_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetBookableHours"];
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
    readonly move_appointment_for_client: {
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
                 *       "starts_at": "2027-01-05T15:00:00Z",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["MoveAppointmentForClient"];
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
    readonly archive_appointment_option: {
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
                 *       "appointment_option_id": "opt_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchiveAppointmentOption"];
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
    readonly change_appointment_option: {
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
                 *       "option": {
                 *         "after_minutes": 15,
                 *         "before_minutes": 0,
                 *         "copy": {
                 *           "en": {
                 *             "name": "60 minutes",
                 *             "summary": "One hour, just for you."
                 *           }
                 *         },
                 *         "deposit": null,
                 *         "held_at": "studio",
                 *         "minutes": 60,
                 *         "paid": "at_booking",
                 *         "pay_days": null,
                 *         "people_max": 1,
                 *         "position": 1,
                 *         "product_id": "prd_00000000010000000000000000",
                 *         "room_ids": [],
                 *         "service_id": "svc_00000000010000000000000000",
                 *         "staff": [
                 *           {
                 *             "own_product_id": null,
                 *             "person_id": "per_00000000010000000000000000"
                 *           }
                 *         ],
                 *         "uses": 1,
                 *         "way": "at_once"
                 *       },
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeAppointmentOption"];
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
    readonly create_appointment_option: {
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
                 *       "option": {
                 *         "after_minutes": 15,
                 *         "before_minutes": 0,
                 *         "copy": {
                 *           "en": {
                 *             "name": "60 minutes",
                 *             "summary": "One hour, just for you."
                 *           }
                 *         },
                 *         "deposit": null,
                 *         "held_at": "studio",
                 *         "minutes": 60,
                 *         "paid": "at_booking",
                 *         "pay_days": null,
                 *         "people_max": 1,
                 *         "position": 1,
                 *         "product_id": "prd_00000000010000000000000000",
                 *         "room_ids": [],
                 *         "service_id": "svc_00000000010000000000000000",
                 *         "staff": [
                 *           {
                 *             "own_product_id": null,
                 *             "person_id": "per_00000000010000000000000000"
                 *           }
                 *         ],
                 *         "uses": 1,
                 *         "way": "at_once"
                 *       }
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateAppointmentOption"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AppointmentOptionCreated"];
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
    readonly list_office_options: {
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
                    readonly "application/json": components["schemas"]["OfficeOptions"];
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
    readonly list_open_requests: {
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
                    readonly "application/json": components["schemas"]["OpenRequests"];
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
    readonly answer_request: {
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
                 *       "answer": {
                 *         "instructor_id": "per_00000000010000000000000000",
                 *         "starts_at": "2027-01-05T15:00:00Z",
                 *         "type": "offer"
                 *       },
                 *       "note": "",
                 *       "request_id": "req_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["AnswerRequest"];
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
    readonly set_time_rules: {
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
                 *       "person_id": "per_00000000010000000000000000",
                 *       "rules": {
                 *         "days_ahead": 60,
                 *         "gap_minutes": 0,
                 *         "most_a_day": null,
                 *         "new_clients": "at_once",
                 *         "notice_minutes": 720,
                 *         "start_every_minutes": 30
                 *       },
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetTimeRules"];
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
    readonly list_standing_times: {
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
    readonly end_standing_time: {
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
                 *       "last_day": "2027-02-23",
                 *       "standing_id": "std_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["EndStandingTime"];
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
    readonly start_standing_time: {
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
                 *       "every_weeks": 1,
                 *       "from": "2027-01-05",
                 *       "instructor_id": "per_00000000010000000000000000",
                 *       "person_id": "per_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "time": "10:00",
                 *       "until": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["StartStandingTime"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["StandingTimeStarted"];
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
    readonly confirm_authenticator: {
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
                 *       "code": "123456"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ConfirmAuthenticator"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["RecoveryCodes"];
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
    readonly remove_authenticator: {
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
                readonly "application/json": components["schemas"]["RemoveAuthenticator"];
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
    readonly start_authenticator: {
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
                readonly "application/json": components["schemas"]["StartAuthenticator"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["AuthenticatorStarted"];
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
    readonly finish_email_sign_in: {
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
                 *       "client": "web",
                 *       "code": "0123 4567"
                 *     }
                 */
                readonly "application/json": components["schemas"]["FinishEmailSignIn"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SignInAnswer"];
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
    readonly start_email_sign_in: {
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
                readonly "application/json": components["schemas"]["StartEmailSignIn"];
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
    readonly finish_outside_sign_in: {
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
                 *       "browser_secret": "from-the-first-step",
                 *       "challenge_id": "cha_00000000010000000000000000",
                 *       "client": "web",
                 *       "code": "from-the-service"
                 *     }
                 */
                readonly "application/json": components["schemas"]["FinishOutsideSignIn"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SignInAnswer"];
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
    readonly start_outside_sign_in: {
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
                 *       "provider": "google"
                 *     }
                 */
                readonly "application/json": components["schemas"]["StartOutsideSignIn"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["OutsideStarted"];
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
    readonly finish_passkey_sign_in: {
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
                 *       "client": "web",
                 *       "passkey": {
                 *         "authenticator_data": "AAAA",
                 *         "client_data": "AAAA",
                 *         "credential_id": "AAAA",
                 *         "signature": "AAAA"
                 *       }
                 *     }
                 */
                readonly "application/json": components["schemas"]["FinishPasskeySignIn"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SignedIn"];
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
    readonly start_passkey_sign_in: {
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
                readonly "application/json": components["schemas"]["StartPasskeySignIn"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PasskeySignInStarted"];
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
    readonly list_passkeys: {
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
                    readonly "application/json": components["schemas"]["Passkeys"];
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
    readonly finish_passkey: {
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
                 *       "authenticator_data": "AAAA",
                 *       "challenge_id": "cha_00000000010000000000000000",
                 *       "client_data": "AAAA",
                 *       "label": "Ana's phone",
                 *       "public_key": "AAAA"
                 *     }
                 */
                readonly "application/json": components["schemas"]["FinishPasskey"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["RecoveryCodes"];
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
    readonly remove_passkey: {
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
                 *       "credential_id": "AAAA"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RemovePasskey"];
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
    readonly start_passkey: {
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
                readonly "application/json": components["schemas"]["StartPasskey"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PasskeyStarted"];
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
    readonly set_password: {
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
                 *       "password": "three blue teapots"
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetPassword"];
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
    readonly sign_in_with_password: {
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
                 *       "client": "web",
                 *       "email": "ana@example.com",
                 *       "password": "three blue teapots"
                 *     }
                 */
                readonly "application/json": components["schemas"]["PasswordSignIn"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SignInAnswer"];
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
    readonly renew_recovery_codes: {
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
                readonly "application/json": components["schemas"]["RenewRecoveryCodes"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["RecoveryCodes"];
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
    readonly finish_second_step: {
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
                 *       "client": "web",
                 *       "proof": {
                 *         "code": "123456",
                 *         "type": "authenticator"
                 *       }
                 *     }
                 */
                readonly "application/json": components["schemas"]["FinishSecondStep"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SignedIn"];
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
    readonly start_confirm: {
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
                readonly "application/json": components["schemas"]["StartConfirm"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SecondStep"];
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
    readonly list_sessions: {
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
                    readonly "application/json": components["schemas"]["Sessions"];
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
    readonly end_session: {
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
                 *       "session_id": "aus_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["EndSession"];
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
    readonly end_my_site_session: {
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
                 *       "site_session_id": "sis_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["EndMySiteSession"];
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
    readonly sign_out: {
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
                readonly "application/json": components["schemas"]["SignOut"];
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
    readonly get_board: {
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
                    readonly "application/json": components["schemas"]["Board"];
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
    readonly set_up_board: {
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
                 *       "kinds": [
                 *         {
                 *           "minutes": 90,
                 *           "name": "Newsletter",
                 *           "task_kind_id": null
                 *         }
                 *       ],
                 *       "lanes": [
                 *         {
                 *           "name": "Marketing",
                 *           "task_lane_id": null
                 *         }
                 *       ],
                 *       "version": 0
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetUpBoard"];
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
    readonly list_card_accounts: {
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
                    readonly "application/json": components["schemas"]["CardAccounts"];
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
    readonly connect_card_account: {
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
                 *       "merchant_id": "mer_00000000010000000000000000",
                 *       "public_key": "pk_test_from_stripe",
                 *       "secret_key": "rk_test_from_stripe"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ConnectCardAccount"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["CardAccount"];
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
    readonly disconnect_card_account: {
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
                 *       "connection_id": "con_00000000010000000000000000",
                 *       "even_if_open": false
                 *     }
                 */
                readonly "application/json": components["schemas"]["DisconnectCardAccount"];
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
    readonly list_change_sets: {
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
                    readonly "application/json": components["schemas"]["ChangeSets"];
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
    readonly apply_changes: {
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
                 *       "change_set_id": "chg_00000000010000000000000000",
                 *       "preview_hash": "the-hash-of-what-was-seen"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ApplyChanges"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ChangesApplied"];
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
    readonly get_change_set: {
        readonly parameters: {
            readonly query: {
                readonly change_set_id: string;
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
                    readonly "application/json": components["schemas"]["ChangeSetInfo"];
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
    readonly propose_changes: {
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
                 *       "changes": [
                 *         {
                 *           "action": "create_tag",
                 *           "input": {
                 *             "color": "#336699",
                 *             "name": "Regulars"
                 *           }
                 *         }
                 *       ],
                 *       "title": "A tag for regulars"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ProposeChanges"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ChangeSetInfo"];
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
    readonly refuse_changes: {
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
                 *       "change_set_id": "chg_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RefuseChanges"];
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
    readonly get_card_form: {
        readonly parameters: {
            readonly query: {
                readonly order_id: string;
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
                    readonly "application/json": components["schemas"]["CardForm"];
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
    readonly list_client_levels: {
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
                    readonly "application/json": components["schemas"]["ClientLevels"];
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
    readonly archive_client_level: {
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
                 *       "client_level_id": "lev_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchiveClientLevel"];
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
    readonly create_client_level: {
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
                 *       "name": "Gold"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateClientLevel"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ClientLevelCreated"];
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
    readonly end_client_level: {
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
                 *       "person_level_id": "ple_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["EndClientLevel"];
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
    readonly give_client_level: {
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
                 *       "client_level_id": "lev_00000000010000000000000000",
                 *       "last_day": null,
                 *       "person_id": "per_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["GiveClientLevel"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ClientLevelGiven"];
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
    readonly order_client_levels: {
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
                 *       "client_level_ids": []
                 *     }
                 */
                readonly "application/json": components["schemas"]["OrderClientLevels"];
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
    readonly rename_client_level: {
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
                 *       "client_level_id": "lev_00000000010000000000000000",
                 *       "name": "Gold"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RenameClientLevel"];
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
    readonly get_company: {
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
                    readonly "application/json": components["schemas"]["CompanyInfo"];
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
    readonly change_company: {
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
                 *       "brand": {
                 *         "color": "#336699"
                 *       },
                 *       "default_language": "en",
                 *       "name": "Harbour Yoga",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeCompany"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["CompanyChanged"];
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
    readonly go_live: {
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
                 *       "merchant_id": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["GoLive"];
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
    readonly cancel_course_run: {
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
                 *       "course_run_id": "crn_00000000010000000000000000",
                 *       "reason": "",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CancelCourseRun"];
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
    readonly change_course_run: {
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
                 *       "course_run_id": "crn_00000000010000000000000000",
                 *       "join_until": "1970-01-01T00:00:00Z",
                 *       "places": 8,
                 *       "single_visits": false,
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeCourseRun"];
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
    readonly create_course_run: {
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
                 *       "days": [
                 *         "2027-01-05",
                 *         "2027-01-12"
                 *       ],
                 *       "draft": false,
                 *       "join_until": null,
                 *       "places": 8,
                 *       "plan": {
                 *         "capacity": 12,
                 *         "instructor_id": null,
                 *         "minutes": 60,
                 *         "online_capacity": 0,
                 *         "room_id": null,
                 *         "time": "09:30"
                 *       },
                 *       "service_id": "svc_00000000010000000000000000",
                 *       "single_visits": false,
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateCourseRun"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["CourseRunCreated"];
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
    readonly leave_course: {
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
                 *       "course_run_id": "crn_00000000010000000000000000",
                 *       "person_id": "per_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["LeaveCourse"];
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
    readonly list_course_runs: {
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
                    readonly "application/json": components["schemas"]["CourseRuns"];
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
    readonly open_course_run: {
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
                 *       "course_run_id": "crn_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["OpenCourseRun"];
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
    readonly list_course_people: {
        readonly parameters: {
            readonly query: {
                readonly course_run_id: string;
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
                    readonly "application/json": components["schemas"]["CoursePeople"];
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
    readonly add_course_session: {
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
                 *       "course_run_id": "crn_00000000010000000000000000",
                 *       "day": "2027-01-19",
                 *       "plan": {
                 *         "capacity": 12,
                 *         "instructor_id": null,
                 *         "minutes": 60,
                 *         "online_capacity": 0,
                 *         "room_id": null,
                 *         "time": "09:30"
                 *       },
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["AddCourseSession"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["CourseSessionAdded"];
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
    readonly let_bill_go: {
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
                readonly "application/json": components["schemas"]["LetBillGo"];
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
    readonly book_for_client: {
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
                 *       "attendance": null,
                 *       "pass_id": null,
                 *       "pays_at_desk": false,
                 *       "person_id": "per_00000000010000000000000000",
                 *       "session_id": "ses_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "when_full": "refuse"
                 *     }
                 */
                readonly "application/json": components["schemas"]["BookForClient"];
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
    readonly cancel_for_client: {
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
                 *       "forgive": false,
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CancelForClient"];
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
    readonly check_in: {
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
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CheckIn"];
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
    readonly forgive_booking: {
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
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ForgiveBooking"];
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
    readonly use_gift_card_for_client: {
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
                 *       "code": "ABCD-EFGH-IJKL-MNOP",
                 *       "person_id": "per_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["UseGiftCardForClient"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["GiftCardUsed"];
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
    readonly mark_no_show: {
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
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["MarkNoShow"];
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
    readonly list_owed: {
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
    readonly list_at_desk: {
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
    readonly get_roster: {
        readonly parameters: {
            readonly query: {
                readonly session_id: string;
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
                    readonly "application/json": components["schemas"]["Roster"];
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
    readonly get_order: {
        readonly parameters: {
            readonly query: {
                readonly order_id: string;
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
                    readonly "application/json": components["schemas"]["OrderInfo"];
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
    readonly drop_sale: {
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
                readonly "application/json": components["schemas"]["DropSale"];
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
    readonly pay_sale: {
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
                 *       "order_id": "ord_00000000010000000000000000",
                 *       "payments": [
                 *         {
                 *           "amount": 0,
                 *           "with": "cash"
                 *         }
                 *       ]
                 *     }
                 */
                readonly "application/json": components["schemas"]["PaySale"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["OrderInfo"];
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
    readonly start_sale: {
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
                 *       "buyer_id": "per_00000000010000000000000000",
                 *       "discount": null,
                 *       "lines": [
                 *         {
                 *           "amount": null,
                 *           "for_person_id": null,
                 *           "product_id": "prd_00000000010000000000000000",
                 *           "quantity": 1
                 *         }
                 *       ],
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "tip": 0
                 *     }
                 */
                readonly "application/json": components["schemas"]["StartSale"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["OrderInfo"];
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
    readonly list_sales: {
        readonly parameters: {
            readonly query: {
                readonly below?: number | null;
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
    readonly undo_check_in: {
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
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["UndoCheckIn"];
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
    readonly use_pass: {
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
                 *       "pass_id": null,
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["UsePass"];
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
    readonly list_discounts: {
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
                    readonly "application/json": components["schemas"]["Discounts"];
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
    readonly change_discount: {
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
                 *       "discount_id": "dsc_00000000010000000000000000",
                 *       "plan": {
                 *         "code": "SUMMER-10",
                 *         "from": null,
                 *         "most_each": 1,
                 *         "most_uses": 100,
                 *         "off": {
                 *           "bps": 1000,
                 *           "type": "percent"
                 *         },
                 *         "until": null
                 *       },
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeDiscount"];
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
    readonly create_discount: {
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
                 *       "merchant_id": null,
                 *       "plan": {
                 *         "code": "SUMMER-10",
                 *         "from": null,
                 *         "most_each": 1,
                 *         "most_uses": 100,
                 *         "off": {
                 *           "bps": 1000,
                 *           "type": "percent"
                 *         },
                 *         "until": null
                 *       }
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateDiscount"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["DiscountCreated"];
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
    readonly archive_form: {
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
                 *       "form_id": "frm_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchiveForm"];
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
    readonly change_form: {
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
                 *       "content": {
                 *         "copy": {
                 *           "en": {
                 *             "text": "It helps your instructor to know.",
                 *             "title": "Before your first visit"
                 *           }
                 *         },
                 *         "questions": [
                 *           {
                 *             "ask": {
                 *               "en": "Is there anything we should be careful with?"
                 *             },
                 *             "key": "injuries",
                 *             "kind": {
                 *               "type": "text"
                 *             },
                 *             "required": false,
                 *             "sensitive": true
                 *           }
                 *         ]
                 *       },
                 *       "form_id": "frm_00000000010000000000000000",
                 *       "name": "Health questions",
                 *       "valid_days": 365,
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeForm"];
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
    readonly create_form: {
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
                 *       "content": {
                 *         "copy": {
                 *           "en": {
                 *             "text": "It helps your instructor to know.",
                 *             "title": "Before your first visit"
                 *           }
                 *         },
                 *         "questions": [
                 *           {
                 *             "ask": {
                 *               "en": "Is there anything we should be careful with?"
                 *             },
                 *             "key": "injuries",
                 *             "kind": {
                 *               "type": "text"
                 *             },
                 *             "required": false,
                 *             "sensitive": true
                 *           }
                 *         ]
                 *       },
                 *       "kind": "intake",
                 *       "name": "Health questions",
                 *       "valid_days": 365
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateForm"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["FormCreated"];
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
    readonly list_forms: {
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
                    readonly "application/json": components["schemas"]["Forms"];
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
    readonly publish_form: {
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
                 *       "content": {
                 *         "copy": {
                 *           "en": {
                 *             "text": "It helps your instructor to know.",
                 *             "title": "Before your first visit"
                 *           }
                 *         },
                 *         "questions": [
                 *           {
                 *             "ask": {
                 *               "en": "Is there anything we should be careful with?"
                 *             },
                 *             "key": "injuries",
                 *             "kind": {
                 *               "type": "text"
                 *             },
                 *             "required": false,
                 *             "sensitive": true
                 *           }
                 *         ]
                 *       },
                 *       "form_id": "frm_00000000010000000000000000",
                 *       "sign_again": "everyone",
                 *       "valid_days": 365,
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["PublishForm"];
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
    readonly set_form_services: {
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
                 *       "asked_for": {
                 *         "type": "everything"
                 *       },
                 *       "form_id": "frm_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetFormServices"];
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
    readonly get_gift_card_code: {
        readonly parameters: {
            readonly query: {
                readonly gift_card_id: string;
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
                    readonly "application/json": components["schemas"]["GiftCardCode"];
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
    readonly use_gift_card: {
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
                 *       "code": "ABCD-EFGH-IJKL-MNOP"
                 *     }
                 */
                readonly "application/json": components["schemas"]["UseGiftCard"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["GiftCardUsed"];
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
    readonly set_instructor: {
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
                 *       "copy": {
                 *         "en": {
                 *           "description": "",
                 *           "name": "Ana",
                 *           "summary": "Teaches slow classes."
                 *         }
                 *       },
                 *       "person_id": "per_00000000010000000000000000",
                 *       "position": 1,
                 *       "published": true
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetInstructor"];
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
    readonly list_staff: {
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
                    readonly "application/json": components["schemas"]["Staff"];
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
    readonly archive_location: {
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
                 *       "location_id": "loc_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchiveLocation"];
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
    readonly change_location: {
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
                 *       "address": {
                 *         "city": "Harbour",
                 *         "country": "US",
                 *         "lines": [
                 *           "1 Harbour Street"
                 *         ],
                 *         "postal_code": "",
                 *         "region": ""
                 *       },
                 *       "location_id": "loc_00000000010000000000000000",
                 *       "name": "Harbour Street",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeLocation"];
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
    readonly create_location: {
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
                 *       "address": {
                 *         "city": "Harbour",
                 *         "country": "US",
                 *         "lines": [
                 *           "1 Harbour Street"
                 *         ],
                 *         "postal_code": "",
                 *         "region": ""
                 *       },
                 *       "name": "Harbour Street",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateLocation"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["LocationCreated"];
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
    readonly stop_marketing: {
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
                 *       "token": "per_00000000010000000000000000.x"
                 *     }
                 */
                readonly "application/json": components["schemas"]["StopMarketing"];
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
    readonly marketing_calendar: {
        readonly parameters: {
            readonly query: {
                readonly first_day: string;
                readonly last_day: string;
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
                    readonly "application/json": components["schemas"]["MarketingCalendar"];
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
    readonly list_campaigns: {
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
                    readonly "application/json": components["schemas"]["Campaigns"];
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
    readonly count_audience: {
        readonly parameters: {
            readonly query: {
                readonly campaign_id: string;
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
                    readonly "application/json": components["schemas"]["AudienceCounts"];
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
    readonly cancel_campaign: {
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
                 *       "campaign_id": "cmp_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["CancelCampaign"];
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
    readonly change_campaign: {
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
                 *       "audience": {
                 *         "away_for_days": null,
                 *         "of": "studio",
                 *         "tag_ids": [],
                 *         "visited_within_days": null
                 *       },
                 *       "campaign_id": "cmp_00000000010000000000000000",
                 *       "letters": {
                 *         "en": {
                 *           "subject": "Our spring schedule is here",
                 *           "text": "Hi {name},\n\nThe new classes start on Monday."
                 *         }
                 *       },
                 *       "name": "Spring schedule",
                 *       "plan_id": null,
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeCampaign"];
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
    readonly create_campaign: {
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
                 *       "audience": {
                 *         "away_for_days": null,
                 *         "of": "studio",
                 *         "tag_ids": [],
                 *         "visited_within_days": 180
                 *       },
                 *       "letters": {
                 *         "en": {
                 *           "subject": "Our spring schedule is here",
                 *           "text": "Hi {name},\n\nThe new classes start on Monday."
                 *         }
                 *       },
                 *       "name": "Spring schedule",
                 *       "plan_id": null,
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateCampaign"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["CampaignCreated"];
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
    readonly schedule_campaign: {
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
                 *       "campaign_id": "cmp_00000000010000000000000000",
                 *       "send_at": null,
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ScheduleCampaign"];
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
    readonly list_channels: {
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
                    readonly "application/json": components["schemas"]["Channels"];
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
    readonly archive_channel: {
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
                 *       "channel_id": "chn_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchiveChannel"];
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
    readonly change_channel: {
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
                 *       "channel_id": "chn_00000000010000000000000000",
                 *       "link": null,
                 *       "name": "Harbour Yoga",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeChannel"];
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
    readonly create_channel: {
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
                 *       "link": "https://www.instagram.com/example",
                 *       "name": "Harbour Yoga",
                 *       "network": "instagram",
                 *       "studio_id": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateChannel"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ChannelCreated"];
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
    readonly set_posting_times: {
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
                 *       "channel_id": "chn_00000000010000000000000000",
                 *       "posting_times": [
                 *         {
                 *           "time": "09:30",
                 *           "weekday": "tuesday"
                 *         },
                 *         {
                 *           "time": "17:00",
                 *           "weekday": "friday"
                 *         }
                 *       ],
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetPostingTimes"];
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
    readonly list_marketing_codes: {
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
                    readonly "application/json": components["schemas"]["MarketingCodes"];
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
    readonly code_results: {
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
                    readonly "application/json": components["schemas"]["CodeResults"];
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
    readonly set_plan_of_code: {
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
                 *       "discount_id": "dsc_00000000010000000000000000",
                 *       "plan_id": "mpl_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetPlanOfCode"];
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
    readonly list_experiments: {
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
                    readonly "application/json": components["schemas"]["Experiments"];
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
    readonly cancel_experiment: {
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
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["CancelExperiment"];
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
    readonly change_experiment: {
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
                 *       "goal": "clicked",
                 *       "goal_days": 14,
                 *       "moves": false,
                 *       "name": "Heading of the home page",
                 *       "slot": "home-heading",
                 *       "version": 1,
                 *       "versions": [
                 *         {
                 *           "content": {
                 *             "button": "",
                 *             "heading": "Yoga by the harbour",
                 *             "link": null,
                 *             "text": ""
                 *           },
                 *           "is_present": true,
                 *           "name": "As it is",
                 *           "share_bps": 5000
                 *         },
                 *         {
                 *           "content": {
                 *             "button": "",
                 *             "heading": "Your first class is on us",
                 *             "link": null,
                 *             "text": ""
                 *           },
                 *           "is_present": false,
                 *           "name": "First class",
                 *           "share_bps": 5000
                 *         }
                 *       ]
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeExperiment"];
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
    readonly create_experiment: {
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
                 *       "goal_days": 7,
                 *       "moves": false,
                 *       "name": "Heading of the home page",
                 *       "slot": "home-heading",
                 *       "versions": [
                 *         {
                 *           "content": {
                 *             "button": "",
                 *             "heading": "Yoga by the harbour",
                 *             "link": null,
                 *             "text": ""
                 *           },
                 *           "is_present": true,
                 *           "name": "As it is",
                 *           "share_bps": 5000
                 *         },
                 *         {
                 *           "content": {
                 *             "button": "",
                 *             "heading": "Your first class is on us",
                 *             "link": null,
                 *             "text": ""
                 *           },
                 *           "is_present": false,
                 *           "name": "First class",
                 *           "share_bps": 5000
                 *         }
                 *       ]
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateExperiment"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ExperimentCreated"];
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
    readonly decide_experiment: {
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
                 *       "version": 1,
                 *       "winner_id": "exv_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["DecideExperiment"];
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
    readonly foresee_experiment: {
        readonly parameters: {
            readonly query: {
                readonly goal: components["schemas"]["ExperimentGoal"];
                readonly least_share_bps: number;
                readonly rate_bps?: number | null;
                readonly slot: string;
                readonly visitors_a_week?: number | null;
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
                    readonly "application/json": components["schemas"]["ExperimentOutlook"];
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
    readonly pause_experiment: {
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
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["PauseExperiment"];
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
    readonly start_experiment: {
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
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["StartExperiment"];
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
    readonly list_feeds: {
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
                    readonly "application/json": components["schemas"]["Feeds"];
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
    readonly change_feed: {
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
                 *       "feed_id": "fed_00000000010000000000000000",
                 *       "hashtag": null,
                 *       "layout": "row",
                 *       "most": 6,
                 *       "name": "Home page",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeFeed"];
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
    readonly create_feed: {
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
                 *       "channel_id": "chn_00000000010000000000000000",
                 *       "hashtag": "prenatalyoga",
                 *       "layout": "grid",
                 *       "most": 9,
                 *       "name": "Home page"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateFeed"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["FeedCreated"];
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
    readonly hide_feed_post: {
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
                 *       "feed_id": "fed_00000000010000000000000000",
                 *       "hidden": true,
                 *       "post_id": "pst_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["HideFeedPost"];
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
    readonly list_feed_posts: {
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
                    readonly "application/json": components["schemas"]["FeedChoices"];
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
    readonly remove_feed: {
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
                 *       "feed_id": "fed_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RemoveFeed"];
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
    readonly list_ideas: {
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
                    readonly "application/json": components["schemas"]["Ideas"];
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
    readonly archive_idea: {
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
                 *       "idea_id": "ide_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchiveIdea"];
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
    readonly change_idea: {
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
                 *       "idea_id": "ide_00000000010000000000000000",
                 *       "note": "",
                 *       "plan_id": null,
                 *       "title": "Show the new props",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeIdea"];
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
    readonly create_idea: {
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
                 *       "note": "A short clip of the shelf before class.",
                 *       "plan_id": null,
                 *       "title": "Show the new props"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateIdea"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["IdeaCreated"];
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
    readonly list_short_links: {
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
                    readonly "application/json": components["schemas"]["ShortLinks"];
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
    readonly change_short_link: {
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
                 *       "code": "7k3mx9a",
                 *       "target": "https://www.example.com/workshops"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeShortLink"];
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
    readonly create_short_link: {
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
                 *       "discount_id": null,
                 *       "medium": "social",
                 *       "plan_id": null,
                 *       "source": "instagram",
                 *       "target": "https://www.example.com/classes"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateShortLink"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ShortLinkInfo"];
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
    readonly list_media: {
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
                    readonly "application/json": components["schemas"]["MediaList"];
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
    readonly change_media: {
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
                 *       "alt_text": "An empty room with twelve mats in the morning sun",
                 *       "credit": "",
                 *       "media_id": "med_00000000010000000000000000",
                 *       "people": "nobody",
                 *       "tags": [
                 *         "morning light"
                 *       ],
                 *       "title": "Morning light",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeMedia"];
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
    readonly start_clip: {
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
                 *       "bytes": 30000000,
                 *       "title": "One minute of stretching"
                 *     }
                 */
                readonly "application/json": components["schemas"]["StartClip"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ClipStarted"];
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
    readonly remove_media: {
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
                 *       "media_id": "med_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RemoveMedia"];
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
    readonly list_networks: {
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
                    readonly "application/json": components["schemas"]["Networks"];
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
    readonly list_marketing_plans: {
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
                    readonly "application/json": components["schemas"]["MarketingPlans"];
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
    readonly archive_marketing_plan: {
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
                 *       "plan_id": "mpl_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchiveMarketingPlan"];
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
    readonly change_marketing_plan: {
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
                 *       "first_day": "2027-01-04",
                 *       "goal": {
                 *         "measure": "bookings",
                 *         "target": 40
                 *       },
                 *       "last_day": "2027-02-14",
                 *       "name": "January launch",
                 *       "plan_id": "mpl_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeMarketingPlan"];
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
    readonly create_marketing_plan: {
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
                 *       "first_day": "2027-01-04",
                 *       "goal": {
                 *         "measure": "bookings",
                 *         "target": 40
                 *       },
                 *       "last_day": "2027-01-31",
                 *       "name": "January launch"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateMarketingPlan"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["MarketingPlanCreated"];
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
    readonly plan_result: {
        readonly parameters: {
            readonly query: {
                readonly plan_id: string;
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
                    readonly "application/json": components["schemas"]["PlanResult"];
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
    readonly list_posts: {
        readonly parameters: {
            readonly query?: {
                readonly after?: string | null;
                readonly idea_id?: string | null;
                readonly plan_id?: string | null;
                readonly state?: components["schemas"]["PostState"] | null;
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
                    readonly "application/json": components["schemas"]["Posts"];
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
    readonly approve_post: {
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
                 *       "post_id": "pst_00000000010000000000000000",
                 *       "version": 1,
                 *       "when": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["ApprovePost"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PostInfo"];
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
    readonly ask_post_approval: {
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
                 *       "post_id": "pst_00000000010000000000000000",
                 *       "version": 1,
                 *       "when": {
                 *         "type": "next_free_time"
                 *       }
                 *     }
                 */
                readonly "application/json": components["schemas"]["AskApproval"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PostInfo"];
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
    readonly cancel_post: {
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
                 *       "post_id": "pst_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["CancelPost"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PostInfo"];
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
    readonly change_post: {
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
                 *       "body": {
                 *         "first_comment": "",
                 *         "media": [],
                 *         "text": "Three new morning classes start in January. See you on the mat!",
                 *         "title": ""
                 *       },
                 *       "kind": "text",
                 *       "plan_id": null,
                 *       "post_id": "pst_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangePost"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PostInfo"];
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
    readonly create_posts: {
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
                 *       "body": {
                 *         "first_comment": "",
                 *         "media": [],
                 *         "text": "Three new morning classes start in January. See you on the mat!",
                 *         "title": ""
                 *       },
                 *       "channel_ids": [
                 *         "chn_00000000010000000000000000"
                 *       ],
                 *       "idea_id": null,
                 *       "kind": "text",
                 *       "plan_id": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreatePosts"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PostsCreated"];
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
    readonly mark_posted: {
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
                 *       "link": "https://www.instagram.com/p/example",
                 *       "post_id": "pst_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["MarkPosted"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PostInfo"];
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
    readonly move_post: {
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
                 *       "post_id": "pst_00000000010000000000000000",
                 *       "version": 1,
                 *       "when": {
                 *         "type": "next_free_time"
                 *       }
                 *     }
                 */
                readonly "application/json": components["schemas"]["MovePost"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PostInfo"];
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
    readonly send_post_back: {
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
                 *       "note": "Please add the price.",
                 *       "post_id": "pst_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["SendPostBack"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PostInfo"];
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
    readonly get_me: {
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
                    readonly "application/json": components["schemas"]["Me"];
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
    readonly get_my_consents: {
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
                    readonly "application/json": components["schemas"]["Consents"];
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
    readonly set_my_consents: {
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
                 *       "marketing_email": true
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetMyConsents"];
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
    readonly list_my_forms: {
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
                    readonly "application/json": components["schemas"]["MyForms"];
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
    readonly get_my_form: {
        readonly parameters: {
            readonly query: {
                readonly form_answer_id: string;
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
                    readonly "application/json": components["schemas"]["FilledForm"];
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
    readonly sign_form: {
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
                 *       "answers": {},
                 *       "edition": 1,
                 *       "form_id": "frm_00000000010000000000000000",
                 *       "person_id": null,
                 *       "signed_name": "Alex Example"
                 *     }
                 */
                readonly "application/json": components["schemas"]["SignForm"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["FormSigned"];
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
    readonly end_my_membership: {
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
                 *       "membership_id": "mbr_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["EndMyMembership"];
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
    readonly freeze_my_membership: {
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
                 *       "from": "2027-01-05",
                 *       "membership_id": "mbr_00000000010000000000000000",
                 *       "until": "2027-01-19"
                 *     }
                 */
                readonly "application/json": components["schemas"]["FreezeMyMembership"];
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
    readonly keep_my_membership: {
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
                 *       "membership_id": "mbr_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["KeepMyMembership"];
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
    readonly unfreeze_my_membership: {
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
                 *       "membership_id": "mbr_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["UnfreezeMyMembership"];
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
    readonly list_my_places: {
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
                    readonly "application/json": components["schemas"]["MyPlaces"];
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
    readonly add_my_place: {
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
                 *       "address": "1 Example Street, second bell",
                 *       "label": "Home",
                 *       "person_id": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["AddMyPlace"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PlaceAdded"];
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
    readonly remove_my_place: {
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
                 *       "client_place_id": "plc_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RemoveMyPlace"];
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
    readonly end_membership: {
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
                 *       "membership_id": "mbr_00000000010000000000000000",
                 *       "when": "as_agreed"
                 *     }
                 */
                readonly "application/json": components["schemas"]["EndMembership"];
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
    readonly freeze_membership: {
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
                 *       "from": "2027-01-05",
                 *       "membership_id": "mbr_00000000010000000000000000",
                 *       "until": "2027-01-19"
                 *     }
                 */
                readonly "application/json": components["schemas"]["FreezeMembership"];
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
    readonly keep_membership: {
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
                 *       "membership_id": "mbr_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["KeepMembership"];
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
    readonly resume_billing: {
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
                 *       "membership_id": "mbr_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ResumeBilling"];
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
    readonly unfreeze_membership: {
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
                 *       "membership_id": "mbr_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["UnfreezeMembership"];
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
    readonly waive_period: {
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
                readonly "application/json": components["schemas"]["WaivePeriod"];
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
    readonly get_cash_drawer: {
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
                    readonly "application/json": components["schemas"]["CashDrawer"];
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
    readonly count_cash: {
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
                 *       "banked": 0,
                 *       "counted": 0,
                 *       "expected": 0,
                 *       "note": null,
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CountCash"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["CashDrawer"];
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
    readonly close_month: {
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
                 *       "merchant_id": null,
                 *       "through": "2026-11-30"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CloseMonth"];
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
    readonly change_credit: {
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
                 *       "amount": 0,
                 *       "note": "The heating did not work",
                 *       "person_id": "per_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeCredit"];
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
    readonly list_payouts: {
        readonly parameters: {
            readonly query?: {
                readonly merchant_id?: string | null;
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
                    readonly "application/json": components["schemas"]["Payouts"];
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
    readonly refund_order: {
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
                 *       "after": "ends",
                 *       "amount": 0,
                 *       "back_to": "original",
                 *       "order_id": "ord_00000000010000000000000000",
                 *       "order_line_id": "oln_00000000010000000000000000",
                 *       "payment_id": "pay_00000000010000000000000000",
                 *       "reason": "Moved away"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RefundOrder"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["Refunded"];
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
    readonly money_statement: {
        readonly parameters: {
            readonly query: {
                readonly from: string;
                readonly merchant_id?: string | null;
                readonly until: string;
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
                    readonly "application/json": components["schemas"]["MoneyStatement"];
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
    readonly list_unused_money: {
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
                    readonly "application/json": components["schemas"]["UnusedMoney"];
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
    readonly note_money_returned: {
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
                 *       "payment_id": "pay_00000000010000000000000000",
                 *       "reason": "Refunded in the Stripe dashboard"
                 *     }
                 */
                readonly "application/json": components["schemas"]["NoteMoneyReturned"];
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
    readonly end_pass: {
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
                 *       "pass_id": "pas_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["EndPass"];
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
    readonly set_pass_end: {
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
                 *       "pass_id": "pas_00000000010000000000000000",
                 *       "until": "2027-06-30"
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetPassEnd"];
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
    readonly freeze_pass: {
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
                 *       "pass_id": "pas_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["FreezePass"];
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
    readonly give_pass: {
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
                 *       "person_id": "per_00000000010000000000000000",
                 *       "product_id": "prd_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["GivePass"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PassGiven"];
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
    readonly unfreeze_pass: {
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
                 *       "pass_id": "pas_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["UnfreezePass"];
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
    readonly change_pass_visits: {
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
                 *       "more": 2,
                 *       "pass_id": "pas_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeVisits"];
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
    readonly list_my_cards: {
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
                    readonly "application/json": components["schemas"]["SavedCards"];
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
    readonly check_my_cards: {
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
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CheckMyCards"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SavedCards"];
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
    readonly get_save_card_form: {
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
                    readonly "application/json": components["schemas"]["SaveCardForm"];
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
    readonly remove_my_card: {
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
                 *       "card_id": "pmt_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RemoveMyCard"];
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
    readonly use_my_card: {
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
                 *       "card_id": "pmt_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["UseMyCard"];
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
    readonly list_people: {
        readonly parameters: {
            readonly query?: {
                readonly after?: string | null;
                readonly limit?: number | null;
                readonly search?: string | null;
                readonly tag_id?: string | null;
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
                    readonly "application/json": components["schemas"]["People"];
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
    readonly archive_person: {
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
                 *       "person_id": "per_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchivePerson"];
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
    readonly list_client_bookings: {
        readonly parameters: {
            readonly query: {
                readonly person_id: string;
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
    readonly change_person: {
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
                 *       "details": {
                 *         "born_on": null,
                 *         "family_name": "Chen",
                 *         "given_name": "Bea",
                 *         "language": null,
                 *         "pronouns": ""
                 *       },
                 *       "person_id": "per_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangePerson"];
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
    readonly get_person_consents: {
        readonly parameters: {
            readonly query: {
                readonly person_id: string;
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
                    readonly "application/json": components["schemas"]["Consents"];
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
    readonly set_person_consents: {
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
                 *       "marketing_email": true,
                 *       "person_id": "per_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetPersonConsents"];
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
    readonly add_contact: {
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
                 *       "address": {
                 *         "phone": "+13055550123",
                 *         "type": "phone"
                 *       },
                 *       "person_id": "per_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["AddContact"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ContactAdded"];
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
    readonly make_main_contact: {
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
                 *       "contact_point_id": "cnt_00000000010000000000000000",
                 *       "person_id": "per_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["MakeMainContact"];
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
    readonly remove_contact: {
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
                 *       "contact_point_id": "cnt_00000000010000000000000000",
                 *       "person_id": "per_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RemoveContact"];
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
    readonly create_person: {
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
                 *       "details": {
                 *         "born_on": null,
                 *         "family_name": "Chen",
                 *         "given_name": "Bea",
                 *         "language": null,
                 *         "pronouns": ""
                 *       },
                 *       "email": "bea@example.com",
                 *       "phone": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreatePerson"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PersonCreated"];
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
    readonly list_client_credit: {
        readonly parameters: {
            readonly query: {
                readonly person_id: string;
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
    readonly list_client_forms: {
        readonly parameters: {
            readonly query: {
                readonly person_id: string;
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
                    readonly "application/json": components["schemas"]["ClientForms"];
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
    readonly note_paper_form: {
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
                 *       "edition": 1,
                 *       "form_id": "frm_00000000010000000000000000",
                 *       "person_id": "per_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["NotePaperForm"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["FormSigned"];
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
    readonly get_client_form: {
        readonly parameters: {
            readonly query: {
                readonly form_answer_id: string;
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
                    readonly "application/json": components["schemas"]["FilledForm"];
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
    readonly remove_guardian: {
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
                 *       "dependent_id": "per_00000000020000000000000000",
                 *       "guardian_id": "per_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RemoveGuardian"];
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
    readonly set_guardian: {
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
                 *       "can_book": true,
                 *       "can_pay": true,
                 *       "dependent_id": "per_00000000020000000000000000",
                 *       "guardian_id": "per_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetGuardian"];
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
    readonly list_client_memberships: {
        readonly parameters: {
            readonly query: {
                readonly person_id: string;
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
    readonly get_person: {
        readonly parameters: {
            readonly query: {
                readonly person_id: string;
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
                    readonly "application/json": components["schemas"]["PersonRecord"];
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
    readonly list_client_orders: {
        readonly parameters: {
            readonly query: {
                readonly person_id: string;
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
    readonly list_client_passes: {
        readonly parameters: {
            readonly query: {
                readonly person_id: string;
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
    readonly list_client_places: {
        readonly parameters: {
            readonly query: {
                readonly person_id: string;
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
                    readonly "application/json": components["schemas"]["ClientPlaces"];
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
    readonly add_client_place: {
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
                 *       "address": "1 Example Street, second bell",
                 *       "label": "Home",
                 *       "person_id": "per_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "travel_minutes": 20
                 *     }
                 */
                readonly "application/json": components["schemas"]["AddClientPlace"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PlaceAdded"];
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
    readonly remove_client_place: {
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
                 *       "client_place_id": "plc_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RemoveClientPlace"];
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
    readonly set_travel_time: {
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
                 *       "client_place_id": "plc_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "travel_minutes": 20
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetTravelTime"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["TravelTimeSet"];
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
    readonly restore_person: {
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
                 *       "person_id": "per_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RestorePerson"];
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
    readonly tag_person: {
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
                 *       "person_id": "per_00000000010000000000000000",
                 *       "tag_id": "tag_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["TagPerson"];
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
    readonly untag_person: {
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
                 *       "person_id": "per_00000000010000000000000000",
                 *       "tag_id": "tag_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["UntagPerson"];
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
    readonly list_places: {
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
                    readonly "application/json": components["schemas"]["Places"];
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
    readonly end_price: {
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
                 *       "price_id": "prc_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["EndPrice"];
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
    readonly set_price: {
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
                 *       "amount": 0,
                 *       "audience": {
                 *         "type": "new_clients"
                 *       },
                 *       "from": null,
                 *       "label": "First week",
                 *       "product_id": "prd_00000000010000000000000000",
                 *       "until": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetPrice"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["PriceSet"];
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
    readonly archive_product: {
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
                 *       "product_id": "prd_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchiveProduct"];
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
    readonly change_product: {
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
                 *       "client_level_id": null,
                 *       "copy": {
                 *         "en": {
                 *           "name": "10 classes",
                 *           "summary": "Good for half a year from your first class."
                 *         }
                 *       },
                 *       "coverage": [
                 *         {
                 *           "appointment_option_id": null,
                 *           "includes_video": false,
                 *           "service_id": null,
                 *           "service_tag_id": null,
                 *           "studio_id": null
                 *         }
                 *       ],
                 *       "digital": "none",
                 *       "on_sale": true,
                 *       "product_id": "prd_00000000010000000000000000",
                 *       "tax_rate_id": null,
                 *       "terms": {
                 *         "type": "pack",
                 *         "uses": 10,
                 *         "valid": {
                 *           "lasts": {
                 *             "count": 180,
                 *             "type": "days"
                 *           },
                 *           "starts": "first_use"
                 *         }
                 *       },
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeProduct"];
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
    readonly create_product: {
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
                 *       "client_level_id": null,
                 *       "copy": {
                 *         "en": {
                 *           "name": "10 classes",
                 *           "summary": "Good for half a year from your first class."
                 *         }
                 *       },
                 *       "coverage": [
                 *         {
                 *           "appointment_option_id": null,
                 *           "includes_video": false,
                 *           "service_id": null,
                 *           "service_tag_id": null,
                 *           "studio_id": null
                 *         }
                 *       ],
                 *       "digital": "none",
                 *       "merchant_id": null,
                 *       "on_sale": false,
                 *       "price": 15000,
                 *       "tax_rate_id": null,
                 *       "terms": {
                 *         "type": "pack",
                 *         "uses": 10,
                 *         "valid": {
                 *           "lasts": {
                 *             "count": 180,
                 *             "type": "days"
                 *           },
                 *           "starts": "first_use"
                 *         }
                 *       }
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateProduct"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ProductCreated"];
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
    readonly list_products: {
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
                    readonly "application/json": components["schemas"]["Products"];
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
    readonly change_project: {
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
                 *       "plan": {
                 *         "due_on": null,
                 *         "led_by": null,
                 *         "name": "Open the second room",
                 *         "starts_on": null,
                 *         "state": "open"
                 *       },
                 *       "project_id": "prj_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeProject"];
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
    readonly create_project: {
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
                 *       "plan": {
                 *         "due_on": null,
                 *         "led_by": null,
                 *         "name": "Open the second room",
                 *         "starts_on": null,
                 *         "state": "open"
                 *       },
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateProject"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ProjectCreated"];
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
    readonly list_roles: {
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
                    readonly "application/json": components["schemas"]["Roles"];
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
    readonly archive_role: {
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
                 *       "custom_role_id": "cro_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchiveRole"];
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
    readonly change_role: {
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
                 *       "custom_role_id": "cro_00000000010000000000000000",
                 *       "name": "Weekend desk",
                 *       "permissions": [
                 *         "people.view",
                 *         "people.edit"
                 *       ],
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeRole"];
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
    readonly create_role: {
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
                 *       "name": "Weekend desk",
                 *       "permissions": [
                 *         "people.view",
                 *         "people.edit"
                 *       ]
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateRole"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["RoleCreated"];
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
    readonly archive_room: {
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
                 *       "room_id": "roo_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchiveRoom"];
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
    readonly change_room: {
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
                 *       "capacity": 16,
                 *       "name": "Main room",
                 *       "room_id": "roo_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeRoom"];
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
    readonly create_room: {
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
                 *       "capacity": 16,
                 *       "location_id": "loc_00000000010000000000000000",
                 *       "name": "Main room",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateRoom"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["RoomCreated"];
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
    readonly get_office_schedule: {
        readonly parameters: {
            readonly query: {
                readonly from: string;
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
                    readonly "application/json": components["schemas"]["OfficeSchedule"];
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
    readonly list_series: {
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
                    readonly "application/json": components["schemas"]["SeriesList"];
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
    readonly change_series: {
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
                 *       "from": "2027-02-02",
                 *       "plan": {
                 *         "capacity": 12,
                 *         "instructor_id": null,
                 *         "minutes": 60,
                 *         "online_capacity": 0,
                 *         "room_id": null,
                 *         "time": "09:30"
                 *       },
                 *       "repeats": {
                 *         "days": [
                 *           "tuesday",
                 *           "thursday"
                 *         ],
                 *         "every_weeks": 1,
                 *         "until": null
                 *       },
                 *       "series_id": "ser_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeSeries"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SeriesCreated"];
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
    readonly create_series: {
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
                 *       "from": "2027-01-05",
                 *       "plan": {
                 *         "capacity": 12,
                 *         "instructor_id": null,
                 *         "minutes": 60,
                 *         "online_capacity": 0,
                 *         "room_id": null,
                 *         "time": "09:30"
                 *       },
                 *       "repeats": {
                 *         "days": [
                 *           "tuesday",
                 *           "thursday"
                 *         ],
                 *         "every_weeks": 1,
                 *         "until": null
                 *       },
                 *       "service_id": "svc_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateSeries"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SeriesCreated"];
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
    readonly end_series: {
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
                 *       "last_day": "2027-02-25",
                 *       "series_id": "ser_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["EndSeries"];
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
    readonly archive_service: {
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
                 *       "service_id": "svc_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchiveService"];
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
    readonly change_service: {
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
                 *       "copy": {
                 *         "en": {
                 *           "description": "",
                 *           "name": "Morning flow",
                 *           "summary": "A slow start to the day."
                 *         }
                 *       },
                 *       "default_capacity": 12,
                 *       "delivery": "in_person",
                 *       "minutes": 60,
                 *       "service_id": "svc_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeService"];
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
    readonly create_service: {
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
                 *       "copy": {
                 *         "en": {
                 *           "description": "",
                 *           "name": "Morning flow",
                 *           "summary": "A slow start to the day."
                 *         }
                 *       },
                 *       "default_capacity": 12,
                 *       "delivery": "in_person",
                 *       "kind": "class",
                 *       "minutes": 60
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateService"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["ServiceCreated"];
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
    readonly cancel_session: {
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
                 *       "reason": "",
                 *       "session_id": "ses_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CancelSession"];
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
    readonly change_session: {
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
                 *       "day": "2027-01-05",
                 *       "plan": {
                 *         "capacity": 12,
                 *         "instructor_id": null,
                 *         "minutes": 60,
                 *         "online_capacity": 0,
                 *         "room_id": null,
                 *         "time": "09:30"
                 *       },
                 *       "session_id": "ses_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeSession"];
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
    readonly create_session: {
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
                 *       "day": "2027-01-05",
                 *       "draft": false,
                 *       "plan": {
                 *         "capacity": 12,
                 *         "instructor_id": null,
                 *         "minutes": 60,
                 *         "online_capacity": 0,
                 *         "room_id": null,
                 *         "time": "09:30"
                 *       },
                 *       "service_id": "svc_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateSession"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SessionCreated"];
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
    readonly open_session: {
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
                 *       "session_id": "ses_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["OpenSession"];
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
    readonly set_up: {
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
                 *       "code": "example-set-up-code",
                 *       "company_name": "Harbour Yoga",
                 *       "currency": "USD",
                 *       "language": "en",
                 *       "owner": {
                 *         "email": "ana@example.com",
                 *         "family_name": "Diaz",
                 *         "given_name": "Ana"
                 *       },
                 *       "studio_name": null,
                 *       "studio_style": "classes",
                 *       "time_zone": "America/New_York"
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetUp"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SignedIn"];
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
    readonly list_sign_in_providers: {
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
                    readonly "application/json": components["schemas"]["SignInProviders"];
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
    readonly remove_sign_in_provider: {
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
                 *       "provider": "google"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RemoveSignInProvider"];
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
    readonly set_sign_in_provider: {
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
                 *       "client_id": "the-company-at-google",
                 *       "provider": "google",
                 *       "secret": {
                 *         "secret": "from-the-service",
                 *         "type": "text"
                 *       }
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetSignInProvider"];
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
    readonly list_sites: {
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
                    readonly "application/json": components["schemas"]["Sites"];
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
    readonly change_site: {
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
                 *       "allows": {
                 *         "payment": true,
                 *         "sign_in": true
                 *       },
                 *       "name": "Our website",
                 *       "origins": [
                 *         "https://www.example.com"
                 *       ],
                 *       "returns": [
                 *         "https://www.example.com/thank-you"
                 *       ],
                 *       "site_id": "sit_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeSite"];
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
    readonly create_site: {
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
                 *       "allows": {
                 *         "payment": true,
                 *         "sign_in": true
                 *       },
                 *       "name": "Our website",
                 *       "origins": [
                 *         "https://www.example.com"
                 *       ],
                 *       "returns": [
                 *         "https://www.example.com/thank-you"
                 *       ],
                 *       "studio_id": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateSite"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SiteCreated"];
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
    readonly remove_site: {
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
                 *       "site_id": "sit_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RemoveSite"];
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
    readonly allow_site_sign_in: {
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
                 *       "asked": {
                 *         "code_challenge": "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM",
                 *         "code_challenge_method": "S256",
                 *         "return_to": "https://www.example.com/book",
                 *         "site_id": "sit_00000000010000000000000000",
                 *         "state": "made-up-by-the-page"
                 *       }
                 *     }
                 */
                readonly "application/json": components["schemas"]["AllowSiteSignIn"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["SiteSignInAllowed"];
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
    readonly get_site_sign_in_asked: {
        readonly parameters: {
            readonly query: {
                readonly code_challenge: string;
                readonly code_challenge_method: string;
                readonly return_to: string;
                readonly site_id: string;
                readonly state?: string | null;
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
                    readonly "application/json": components["schemas"]["SiteSignInAsked"];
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
    readonly set_booking_rules: {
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
                 *       "rules": {
                 *         "cancel_minutes": 720,
                 *         "closes_minutes": 0,
                 *         "extra_days": 7,
                 *         "late_cancel": "keep_use",
                 *         "no_show": "keep_use",
                 *         "offer_minutes": 60,
                 *         "opens_days": 60,
                 *         "quiet_minutes": 120,
                 *         "remind_hours": 24,
                 *         "waitlist": "book_them",
                 *         "waitlist_most": 20,
                 *         "without_pass": "refuse"
                 *       },
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetBookingRules"];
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
    readonly change_studio: {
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
                 *       "language": "en",
                 *       "name": "Harbour Yoga North",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "style": "both",
                 *       "time_zone": "America/New_York",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeStudio"];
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
    readonly close_studio: {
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
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CloseStudio"];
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
    readonly create_studio: {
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
                 *       "language": "en",
                 *       "name": "Harbour Yoga North",
                 *       "style": "both",
                 *       "time_zone": "America/New_York"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateStudio"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["StudioCreated"];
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
    readonly open_studio: {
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
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["OpenStudio"];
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
    readonly list_tags: {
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
                    readonly "application/json": components["schemas"]["Tags"];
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
    readonly archive_tag: {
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
                 *       "tag_id": "tag_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ArchiveTag"];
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
    readonly change_tag: {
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
                 *       "color": "#336699",
                 *       "name": "Teacher training",
                 *       "tag_id": "tag_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeTag"];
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
    readonly create_tag: {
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
                 *       "color": "#336699",
                 *       "name": "Teacher training"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateTag"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["TagCreated"];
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
    readonly change_task: {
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
                 *       "plan": {
                 *         "due_on": null,
                 *         "minutes": 90,
                 *         "notes": "",
                 *         "person_id": null,
                 *         "priority": "medium",
                 *         "project_id": null,
                 *         "review": "not_needed",
                 *         "starts_on": null,
                 *         "task_kind_id": null,
                 *         "task_lane_id": null,
                 *         "title": "Photos for the January newsletter"
                 *       },
                 *       "task_id": "tsk_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["ChangeTask"];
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
    readonly list_closed_tasks: {
        readonly parameters: {
            readonly query: {
                readonly after?: string | null;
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
                    readonly "application/json": components["schemas"]["ClosedTasks"];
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
    readonly comment_on_task: {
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
                 *       "task_id": "tsk_00000000010000000000000000",
                 *       "text": "The first three photos are ready."
                 *     }
                 */
                readonly "application/json": components["schemas"]["CommentOnTask"];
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
    readonly create_task: {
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
                 *       "plan": {
                 *         "due_on": null,
                 *         "minutes": 90,
                 *         "notes": "",
                 *         "person_id": null,
                 *         "priority": "medium",
                 *         "project_id": null,
                 *         "review": "not_needed",
                 *         "starts_on": null,
                 *         "task_kind_id": null,
                 *         "task_lane_id": null,
                 *         "title": "Photos for the January newsletter"
                 *       },
                 *       "state": "todo",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["CreateTask"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["TaskCreated"];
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
    readonly move_task: {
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
                 *       "before": null,
                 *       "state": "in_progress",
                 *       "task_id": "tsk_00000000010000000000000000",
                 *       "task_lane_id": null,
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["MoveTask"];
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
    readonly get_task: {
        readonly parameters: {
            readonly query: {
                readonly task_id: string;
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
                    readonly "application/json": components["schemas"]["TaskDetail"];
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
    readonly list_tax_rates: {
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
                    readonly "application/json": components["schemas"]["TaxRates"];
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
    readonly add_tax_rate: {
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
                 *       "from": "2027-01-01",
                 *       "merchant_id": null,
                 *       "name": "City sales tax",
                 *       "rate_millionths": 88750
                 *     }
                 */
                readonly "application/json": components["schemas"]["AddTaxRate"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["TaxRateAdded"];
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
    readonly end_tax_rate: {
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
                 *       "tax_rate_id": "tax_00000000010000000000000000",
                 *       "until": "2027-12-31"
                 *     }
                 */
                readonly "application/json": components["schemas"]["EndTaxRate"];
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
    readonly list_team: {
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
                    readonly "application/json": components["schemas"]["Team"];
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
    readonly give_role: {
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
                 *       "person_id": "per_00000000010000000000000000",
                 *       "role": {
                 *         "role": "front_desk",
                 *         "type": "named"
                 *       },
                 *       "studio_id": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["GiveRole"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["RoleGiven"];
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
    readonly take_role: {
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
                 *       "role_grant_id": "rol_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["TakeRole"];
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
    readonly list_time_cards: {
        readonly parameters: {
            readonly query: {
                readonly day?: string | null;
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
                    readonly "application/json": components["schemas"]["TimeCards"];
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
    readonly approve_week: {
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
                 *       "monday": "2027-01-04",
                 *       "person_id": "per_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 2
                 *     }
                 */
                readonly "application/json": components["schemas"]["ApproveWeek"];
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
    readonly give_back_week: {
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
                 *       "because": "Is Tuesday missing?",
                 *       "monday": "2027-01-04",
                 *       "person_id": "per_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 2
                 *     }
                 */
                readonly "application/json": components["schemas"]["GiveBackWeek"];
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
    readonly set_hour_limits: {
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
                 *       "limits": {
                 *         "most_minutes": 900,
                 *         "usual_minutes": 600
                 *       },
                 *       "person_id": "per_00000000010000000000000000",
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetHourLimits"];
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
    readonly remove_time_line: {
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
                 *       "time_line_id": "tim_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["RemoveTimeLine"];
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
    readonly save_time_line: {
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
                 *       "person_id": "per_00000000010000000000000000",
                 *       "plan": {
                 *         "day": "2027-01-04",
                 *         "minutes": 45,
                 *         "note": "Called the printer about the posters",
                 *         "task_id": null
                 *       },
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "time_line_id": null
                 *     }
                 */
                readonly "application/json": components["schemas"]["SaveTimeLine"];
            };
        };
        readonly responses: {
            /** @description Done */
            readonly 200: {
                headers: {
                    readonly [name: string]: unknown;
                };
                content: {
                    readonly "application/json": components["schemas"]["TimeLineSaved"];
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
    readonly get_time_card: {
        readonly parameters: {
            readonly query: {
                readonly day?: string | null;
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
                    readonly "application/json": components["schemas"]["TimeCard"];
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
    readonly get_pay_hours: {
        readonly parameters: {
            readonly query: {
                readonly day: string;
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
                    readonly "application/json": components["schemas"]["PayHours"];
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
    readonly set_pay_period: {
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
                 *       "period": {
                 *         "first_monday": "2027-01-04",
                 *         "weeks": 2
                 *       },
                 *       "studio_id": "stu_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["SetPayPeriod"];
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
    readonly send_week: {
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
                 *       "monday": "2027-01-04",
                 *       "person_id": "per_00000000010000000000000000",
                 *       "reason": "",
                 *       "studio_id": "stu_00000000010000000000000000",
                 *       "version": 1
                 *     }
                 */
                readonly "application/json": components["schemas"]["SendWeek"];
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
    readonly list_backups: {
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
                    readonly "application/json": components["schemas"]["Backups"];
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
    readonly compare_backup: {
        readonly parameters: {
            readonly query: {
                readonly backup_id: string;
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
                    readonly "application/json": components["schemas"]["BackupComparison"];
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
    readonly make_backup: {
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
                readonly "application/json": components["schemas"]["MakeBackup"];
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
    readonly try_backup: {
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
                 *       "backup_id": "bak_00000000010000000000000000"
                 *     }
                 */
                readonly "application/json": components["schemas"]["TryBackup"];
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
}
