import type { Schemas } from '../api/client.ts';
import { clockText } from '../domain/days.ts';
import { moneyText } from '../domain/money.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';

type Late = Schemas['LateCost'];

/** What a late cancel takes, in words that fit the client and the desk. */
export function useLateTexts() {
  const texts = useMessages().bookingPage;
  const language = useLanguage();
  const moneyOf = ({ amount, currency }: Schemas['LateFee']) =>
    moneyText(amount, currency, language);
  const costs = ({ loss, fee }: Late): string =>
    fee == null ? texts.lateWill[loss] : texts.lateWillFee(moneyOf(fee));
  return {
    /** Before it is done. That it is late is only worth a word if it costs something. */
    costs: (late: Late, isLate: string): string =>
      late.loss === 'nothing' ? costs(late) : `${isLate} ${costs(late)}`,
    /** Afterwards. A fee that is not asked for yet has a time, on the clock of the studio. */
    cost: ({ loss, fee }: Late, zone: string): string =>
      fee == null
        ? texts.lateDid[loss]
        : fee.due_at == null
          ? texts.lateDidFee(moneyOf(fee))
          : texts.lateDidFeeFrom(moneyOf(fee), clockText(zone, fee.due_at, language)),
  };
}
