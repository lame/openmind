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
         * @description Sets or replaces the password of the person who asks, who must have signed in within the last 10 minutes. Every other browser and phone is signed out.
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
}
export type webhooks = Record<string, never>;
export interface components {
    schemas: {
        /** @description The versions of the API this instance answers, both included. */
        readonly ApiVersions: {
            /** Format: uint16 */
            readonly newest: number;
            /** Format: uint16 */
            readonly oldest: number;
        };
        /** @description For the app. It is shown once. */
        readonly AuthenticatorStarted: {
            /** @description To show as a QR code. */
            readonly address: string;
            /** @description To type into the app by hand. */
            readonly secret: string;
        };
        /** @description How the company looks. Everything may be missing: the app has its own look. */
        readonly Brand: {
            /** @description The main colour, such as `#336699`. */
            readonly color?: string | null;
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
        /**
         * @description The program a person signed in with.
         * @enum {string}
         */
        readonly Client: "web" | "ios" | "android";
        /** @description The same for every address, whether somebody has it or not. */
        readonly CodeSent: {
            /** @description To send back with the code. */
            readonly challenge_id: string;
            /** Format: uint8 */
            readonly minutes: number;
        };
        readonly CompanyChanged: {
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
        /** @description Nothing more to say. */
        readonly Done: Record<string, never>;
        /** @description Signs another browser or phone out. */
        readonly EndSession: {
            readonly session_id: string;
        };
        readonly FieldCode: ("missing" | "too_short" | "too_long" | "wrong_form") | "well_known";
        readonly FieldProblem: {
            readonly code: components["schemas"]["FieldCode"];
            readonly field: string;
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
            /** @description What `getPublicKey()` gives. */
            readonly public_key: string;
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
        readonly HeldRole: {
            readonly role: components["schemas"]["Role"];
            /** @description Without one, the role is held in the whole company. */
            readonly studio_id?: string | null;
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
        readonly Me: {
            readonly family_name: string;
            readonly given_name: string;
            readonly has_password: boolean;
            readonly person_id: string;
            /** @description Empty for a client. */
            readonly roles: readonly components["schemas"]["HeldRole"][];
            /** @description The second factors that would be asked for at the next sign-in. */
            readonly second_ways: readonly components["schemas"]["SecondWay"][];
            /** @description Whether they may take serious steps now, such as a refund, without signing in again. */
            readonly strong: boolean;
        };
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
        /** @description The person who may do everything. More owners can be added later. */
        readonly Owner: {
            readonly email: string;
            readonly family_name: string;
            readonly given_name: string;
        };
        readonly Param: number | string;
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
        readonly PasswordSignIn: {
            readonly client: components["schemas"]["Client"];
            readonly email: string;
            readonly password: string;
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
        readonly ProblemCode: ("unreadable_request" | "too_large" | "wrong_fields" | "needs_idempotency_key" | "needs_sign_in" | "not_allowed" | "not_found" | "changed_meanwhile" | "too_many_requests" | "unavailable") | "key_used_before" | "needs_fresh_sign_in" | "needs_strong_sign_in" | "needs_person" | "wrong_code" | "code_over" | "wrong_password" | "shown_once" | "use_email_code" | "already_there" | "already_set_up" | "not_set_up" | "service_unavailable";
        /** @description How a person proved who they are. */
        readonly Proof: ("email_code" | "password" | "passkey" | "authenticator" | "recovery_code") | "outside";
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
        /**
         * @description For the day the phone is lost. They are shown once, and each works once. Empty if the person has
         *     some already, from another second factor.
         */
        readonly RecoveryCodes: {
            readonly codes: readonly string[];
        };
        readonly RemoveAuthenticator: Record<string, never>;
        readonly RemovePasskey: {
            readonly credential_id: string;
        };
        readonly RemoveSignInProvider: {
            readonly provider: components["schemas"]["Provider"];
        };
        readonly RenewRecoveryCodes: Record<string, never>;
        /** @enum {string} */
        readonly Role: "owner" | "admin" | "manager" | "front_desk" | "instructor" | "bookkeeper" | "marketer";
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
        };
        /** @description Replaces the password, or sets the first one. */
        readonly SetPassword: {
            /** @description Between 10 and 128 letters. No rules about signs, but not only digits. */
            readonly password: string;
        };
        /** @description Turns a service on, or changes our name and secret there. */
        readonly SetSignInProvider: {
            readonly client_id: string;
            readonly provider: components["schemas"]["Provider"];
            readonly secret: components["schemas"]["ServiceSecret"];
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
        readonly SignedIn: {
            /** @description Someone new, whose name is not known yet. */
            readonly needs_name: boolean;
            readonly person_id: string;
            /** @description For phones, to send as `Authorization: Bearer`. A browser gets a cookie in its place. */
            readonly token?: string | null;
        };
        /** @description What a right first step leads to. */
        readonly SignInAnswer: components["schemas"]["SignedIn"] | components["schemas"]["SecondStep"];
        readonly SignInProviders: {
            /** @description Every service there could be. */
            readonly items: readonly components["schemas"]["ProviderInfo"][];
        };
        readonly SignOut: Record<string, never>;
        readonly StartAuthenticator: Record<string, never>;
        /** @description Asks someone who is signed in for their second factor again, before a serious step. */
        readonly StartConfirm: Record<string, never>;
        readonly StartEmailSignIn: {
            readonly email: string;
            /** @description For the email, such as `es`. Without it, the company's language is used. */
            readonly language?: string | null;
        };
        readonly StartOutsideSignIn: {
            readonly provider: components["schemas"]["Provider"];
        };
        readonly StartPasskey: Record<string, never>;
        readonly StartPasskeySignIn: Record<string, never>;
        /**
         * @description How a studio works most of the time. It decides what the first screens show, never what can be
         *     done.
         */
        readonly StudioStyle: "both" | "classes" | "private";
        readonly UpdateMe: {
            /** @description May be empty. */
            readonly family_name: string;
            readonly given_name: string;
        };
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
}
