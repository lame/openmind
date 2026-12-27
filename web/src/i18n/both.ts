/** A text that is missing in Spanish does not compile. */
/* @__NO_SIDE_EFFECTS__ */
export const both = <T>(en: T, es: NoInfer<T>): Readonly<Record<'en' | 'es', T>> => ({ en, es });
