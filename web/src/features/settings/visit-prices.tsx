import type { Schemas } from '../../api/client.ts';
import { inLanguage } from '../../domain/copy.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { useOwnLanguage } from '../../parts/company.ts';
import { SelectField } from '../../parts/form.tsx';
import { usePlatform } from '../../platform/platform.ts';

type Product = Schemas['ProductInfo'];
type Line = Schemas['CoverageLine'];

/** It is for every session of a service, or of one kind of it, whatever tag and studio. */
const isPlain = (line: Line): boolean => line.service_tag_id == null && line.studio_id == null;

/**
 * Whether a visit that is sold with it can be this session: all that one of its lines names fits.
 * Which tags a service has is not told here, so a line with a tag may fit.
 */
export const covers =
  (service: string, option?: string) =>
  ({ coverage }: Product): boolean =>
    coverage.some(
      (line) =>
        (line.service_id ?? service) === service &&
        (line.appointment_option_id == null || line.appointment_option_id === option) &&
        [line.service_id, line.service_tag_id, line.appointment_option_id].some(Boolean),
    );

/** The same, without any doubt. */
export const surelyCovers =
  (service: string, option?: string) =>
  (product: Product): boolean =>
    covers(service, option)({ ...product, coverage: product.coverage.filter(isPlain) });

/** A price by its name, such as "One visit · $120.00". */
export function usePriceText(): (product: Product) => string {
  const language = useLanguage();
  const own = useOwnLanguage();
  const { now } = usePlatform();
  // A clock that is a little behind that of the server still shows a price that was just set.
  const at = now().getTime() + 5 * 60_000;
  const { limited } = useMessages().optionsPage;
  return ({ copy, prices, currency, coverage }) => {
    // Those that are over are not in the list. Of the others, the lowest is what everyone pays.
    const amounts = prices
      .filter(
        ({ audience, from }) => audience.type === 'everyone' && new Date(from).getTime() <= at,
      )
      .map(({ amount }) => amount);
    const name = inLanguage(copy, language, own)?.name ?? '…';
    const amount = amounts.length > 0 && moneyText(Math.min(...amounts), currency, language);
    const limit = !coverage.some(isPlain) && limited;
    return [name, amount, limit].filter(Boolean).join(' · ');
  };
}

type Rate = Schemas['TaxRateInfo'];

/** One for each name: rows of one name are versions of one rate, of which the last that began holds. */
export function ratesOn(rates: readonly Rate[], seller: string, today: string): Rate[] {
  // One that was taken back ends before it begins.
  const standing = rates
    .filter(({ merchant_id, from, until }) => merchant_id === seller && (until ?? from) >= from)
    .toSorted((one, other) => one.from.localeCompare(other.from));
  return [...new Set(standing.map(({ name }) => name))].flatMap((name) => {
    const versions = standing.filter((one) => one.name === name);
    const last = versions.at(-1);
    const isOver = last?.until != null && last.until < today;
    const now = versions.findLast(({ from }) => from <= today) ?? versions[0];
    return now === undefined || isOver ? [] : [now];
  });
}

export function TaxField({ rates }: { rates: readonly Rate[] }) {
  const texts = useMessages().optionsPage;
  const language = useLanguage();
  const share = new Intl.NumberFormat(language, { style: 'percent', maximumFractionDigits: 4 });
  return (
    <SelectField
      name="tax_rate_id"
      label={texts.tax}
      choices={[
        ['', texts.noTax],
        ...rates.map(
          ({ tax_rate_id, name, rate_millionths }) =>
            [tax_rate_id, `${name} · ${share.format(rate_millionths / 1_000_000)}`] as const,
        ),
      ]}
    />
  );
}
