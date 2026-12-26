const en = {
  loading: 'One moment…',
  notSetUp: 'This studio is not set up yet.',
  offline: 'There is no connection. Your studio is still there.',
  problem: (reference: string) =>
    `Something went wrong. If you ask for help, mention ${reference}.`,
  tryAgain: 'Try again',
  languages: 'Languages',
  version: 'Version',
};

/** A text that is missing in another language does not compile. */
export type Messages = typeof en;

const es: Messages = {
  loading: 'Un momento…',
  notSetUp: 'Este estudio todavía no está configurado.',
  offline: 'No hay conexión. Tu estudio sigue ahí.',
  problem: (reference) => `Algo salió mal. Si pides ayuda, menciona ${reference}.`,
  tryAgain: 'Intentar de nuevo',
  languages: 'Idiomas',
  version: 'Versión',
};

export type AppLanguage = 'en' | 'es';
const MESSAGES: Readonly<Record<AppLanguage, Messages>> = { en, es };

export const messagesIn = (language: AppLanguage): Messages => MESSAGES[language];

/** The first language of the reader that the app speaks. */
export function pickLanguage(wanted: readonly string[]): AppLanguage {
  const spoken = wanted.map((tag) => tag.toLowerCase().split('-')[0]);
  return spoken.find((tag) => tag === 'en' || tag === 'es') ?? 'en';
}
