import type { Schemas } from '../api/client.ts';
import { moneyText } from '../domain/money.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';

/** Such as "10% off". */
export function useOffText(): (off: Schemas['CodeOff'], currency: string) => string {
  const texts = useMessages().discountsPage;
  const language = useLanguage();
  return (off, currency) =>
    texts.offText(
      off.type === 'percent' ? `${off.bps / 100}%` : moneyText(off.amount, currency, language),
    );
}
