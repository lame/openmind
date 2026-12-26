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
         * @description Signs in the person whose email address the code was sent to. Someone new becomes a client.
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
        /** @description Nothing more to say. */
        readonly Done: Record<string, never>;
        /** @description Signs another browser or phone out. */
        readonly EndSession: {
            readonly session_id: string;
        };
        /** @enum {string} */
        readonly FieldCode: "missing" | "too_long" | "wrong_form";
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
        };
        readonly Me: {
            readonly family_name: string;
            readonly given_name: string;
            readonly person_id: string;
            /** @description Empty for a client. */
            readonly roles: readonly components["schemas"]["HeldRole"][];
            /** @description Whether they may take serious steps now, such as a refund, without signing in again. */
            readonly strong: boolean;
        };
        /** @description The person who may do everything. More owners can be added later. */
        readonly Owner: {
            readonly email: string;
            readonly family_name: string;
            readonly given_name: string;
        };
        readonly Param: number | string;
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
        readonly ProblemCode: ("unreadable_request" | "too_large" | "wrong_fields" | "needs_idempotency_key" | "needs_sign_in" | "needs_strong_sign_in" | "not_allowed" | "not_found" | "changed_meanwhile" | "too_many_requests" | "unavailable") | "key_used_before" | "needs_person" | "wrong_code" | "code_over" | "already_set_up" | "not_set_up";
        /**
         * @description How a person proved who they are.
         * @enum {string}
         */
        readonly Proof: "email_code" | "passkey" | "authenticator";
        /** @enum {string} */
        readonly Role: "owner" | "admin" | "manager" | "front_desk" | "instructor" | "bookkeeper" | "marketer";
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
        readonly SignOut: Record<string, never>;
        readonly StartEmailSignIn: {
            readonly email: string;
            /** @description For the email, such as `es`. Without it, the company's language is used. */
            readonly language?: string | null;
        };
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
}
