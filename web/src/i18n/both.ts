/** A text that is missing in Spanish does not compile. */
export const both = <T>(en: T, es: NoInfer<T>): Readonly<Record<'en' | 'es', T>> => ({ en, es });
