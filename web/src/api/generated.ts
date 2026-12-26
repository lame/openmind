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
        readonly CompanyChanged: {
            /**
             * Format: uint32
             * @description To send with the next change.
             */
            readonly version: number;
        };
        /** @enum {string} */
        readonly FieldCode: "missing" | "too_long" | "wrong_form";
        readonly FieldProblem: {
            readonly code: components["schemas"]["FieldCode"];
            readonly field: string;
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
        readonly ProblemCode: ("unreadable_request" | "too_large" | "wrong_fields" | "needs_idempotency_key" | "needs_sign_in" | "needs_strong_sign_in" | "not_allowed" | "not_found" | "changed_meanwhile" | "unavailable") | "key_used_before" | "needs_person" | "not_set_up";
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
}
