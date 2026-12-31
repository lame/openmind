import { createContext, useContext } from 'react';
import type { AppLanguage } from '../i18n/messages.ts';
import type { LiveTexts } from '../i18n/room.ts';

export interface Spoken {
  readonly language: AppLanguage;
  readonly texts: LiveTexts;
}

const Said = createContext<Spoken | null>(null);
export const SpokenProvider = Said.Provider;

export function useSpoken(): Spoken {
  const spoken = useContext(Said);
  if (spoken === null) {
    throw new Error('useSpoken outside of SpokenProvider');
  }
  return spoken;
}

const TEXTS = {
  en: async () => (await import('../i18n/room.ts?only=en')).room('en'),
  es: async () => (await import('../i18n/room.ts?only=es')).room('es'),
};

export const loadSpoken = async (language: AppLanguage): Promise<Spoken> => ({
  language,
  texts: await TEXTS[language](),
});
