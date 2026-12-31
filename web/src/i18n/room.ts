import type { AppLanguage } from './language.ts';
import { live } from './texts/live.ts';
import { liveKit } from './texts/live-kit.ts';

/** What the live page says. It has no text of the other pages, so that it opens fast on a phone. */
export const room = (language: AppLanguage) => ({
  page: live[language],
  kit: liveKit[language],
});

export type LiveTexts = ReturnType<typeof room>;
