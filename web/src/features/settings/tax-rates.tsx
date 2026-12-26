import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText, dayIn, later } from '../../domain/days.ts';
import { millionthsOf } from '../../domain/percent.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { useRateText } from './visit-prices.tsx';

type Rate = Schemas['TaxRateInfo'];
type Sellers = readonly Schemas['Seller'][];

/** What holds or is to come, without those that a newer one of the same name took the place of. They
 * do not come back when that one ends. */
function standing(rates: readonly Rate[], todayOf: (seller: string) => string): Rate[] {
  // One that was taken back ends before it begins, and never was.
  const stood = rates.filter(({ from, until }) => until == null || until >= from);
  const isReplaced = ({ merchant_id, name, from }: Rate): boolean =>
    stood.some(
      (one) =>
        one.merchant_id === merchant_id &&
        one.name === name &&
        one.from > from &&
        one.from <= todayOf(merchant_id),
    );
  return stood.filter(
    (rate) => !isReplaced(rate) && (rate.until == null || rate.until >= todayOf(rate.merchant_id)),
  );
}

export function TaxRates({ sellers, canEdit }: { sellers: Sellers; canEdit: boolean }) {
  const texts = useMessages().productsPage;
  const { now } = usePlatform();
  // Taxes go by the days of the seller, wherever the reader is.
  const todayOf = (seller: string): string => {
    const found = sellers.find(({ merchant_id }) => merchant_id === seller);
    return dayIn(found?.time_zone ?? 'UTC', now());
  };
  return (
    <Section title={texts.taxes}>
      <Note>{texts.taxesWhy}</Note>
      <Shown reading={useRead('/api/v1/tax-rates')}>
        {({ items }) => (
          <List>
            {standing(items, todayOf).map((rate) => (
              <OneRate
                key={rate.tax_rate_id}
                rate={rate}
                today={todayOf(rate.merchant_id)}
                canEdit={canEdit}
              />
            ))}
          </List>
        )}
      </Shown>
      {canEdit && <AddRate sellers={sellers} today={todayOf(sellers[0]?.merchant_id ?? '')} />}
    </Section>
  );
}

function OneRate({ rate, today, canEdit }: { rate: Rate; today: string; canEdit: boolean }) {
  const texts = useMessages().productsPage;
  const language = useLanguage();
  const rateText = useRateText();
  const { from, until } = rate;
  const said = [
    rateText(rate),
    from > today ? texts.fromDay(dateText(from, language)) : '',
    until == null ? '' : texts.untilDay(dateText(until, language)),
  ];
  const isPlanned = from > today;
  const actions =
    canEdit && (isPlanned ? <TakeBack rate={rate} /> : <EndRate rate={rate} today={today} />);
  return <Item actions={actions}>{said.filter((one) => one !== '').join(' · ')}</Item>;
}

/** The last day of one that holds: today or later. */
function EndRate({ rate, today }: { rate: Rate; today: string }) {
  const texts = useMessages().productsPage;
  const { tax_rate_id, name, until } = rate;
  return (
    <OpenForm label={texts.end} said={texts.endTax(name)} title={texts.endTax(name)}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/tax-rates/end"
          needs={() => ['until']}
          read={(typed) => ({ tax_rate_id, until: typed.text('until') })}
          submit={texts.end}
          onDone={close}
          more={cancel}
        >
          <p>{texts.endTaxWhy}</p>
          <TextField name="until" type="date" label={texts.until} value={until ?? today} />
        </ActForm>
      )}
    </OpenForm>
  );
}

/** One that has not begun never does, which the server knows by an end on the day before. */
function TakeBack({ rate }: { rate: Rate }) {
  const texts = useMessages().productsPage;
  const { tax_rate_id, name, from } = rate;
  return (
    <ActButton
      path="/api/v1/tax-rates/end"
      input={{ tax_rate_id, until: later(from, -1) }}
      said={texts.takeBackTax(name)}
    >
      {texts.takeBack}
    </ActButton>
  );
}

function AddRate({ sellers, today }: { sellers: Sellers; today: string }) {
  const texts = useMessages().productsPage;
  return (
    <OpenForm label={texts.addTax}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/tax-rates/add"
          needs={() => ['name', 'percent', 'from']}
          misfits={(typed) => (millionthsOf(typed.text('percent')) === null ? ['percent'] : [])}
          marks={{ rate_millionths: ['percent'] }}
          read={(typed) => ({
            merchant_id: typed.maybe('merchant_id') ?? sellers[0]?.merchant_id ?? null,
            name: typed.text('name'),
            rate_millionths: millionthsOf(typed.text('percent')) ?? 0,
            from: typed.text('from'),
          })}
          onDone={close}
          more={cancel}
        >
          {sellers.length > 1 && (
            <SelectField
              name="merchant_id"
              label={texts.seller}
              choices={sellers.map(({ merchant_id, name }) => [merchant_id, name])}
            />
          )}
          <TextField name="name" label={texts.taxName} hint={texts.taxNameHint} />
          <TextField name="percent" label={texts.percent} />
          <TextField name="from" type="date" label={texts.from} value={today} />
        </ActForm>
      )}
    </OpenForm>
  );
}
