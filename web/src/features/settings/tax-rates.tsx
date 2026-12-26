import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText } from '../../domain/days.ts';
import { millionthsOf } from '../../domain/percent.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { SelectField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { useRateText } from './visit-prices.tsx';

type Rate = Schemas['TaxRateInfo'];
type Sellers = readonly Schemas['Seller'][];

/** Today, on the clock of the reader. */
function useToday(): string {
  const { now, timeZone } = usePlatform();
  return new Intl.DateTimeFormat('sv-SE', { timeZone }).format(now());
}

/** What holds or is to come. One that was taken back ends before it begins. */
const isLeft = ({ from, until }: Rate, today: string): boolean =>
  until == null || (until >= from && until >= today);

/** Without those that a newer one of the same name has taken the place of. */
function standing(rates: readonly Rate[], today: string): Rate[] {
  const left = rates.filter((rate) => isLeft(rate, today));
  const isReplaced = ({ merchant_id, name, from }: Rate): boolean =>
    left.some(
      (one) =>
        one.merchant_id === merchant_id &&
        one.name === name &&
        one.from > from &&
        one.from <= today,
    );
  return left.filter((rate) => !isReplaced(rate));
}

export function TaxRates({ sellers, canEdit }: { sellers: Sellers; canEdit: boolean }) {
  const texts = useMessages().productsPage;
  const today = useToday();
  return (
    <Section title={texts.taxes}>
      <Note>{texts.taxesWhy}</Note>
      <Shown reading={useRead('/api/v1/tax-rates')}>
        {({ items }) => (
          <List>
            {standing(items, today).map((rate) => (
              <OneRate key={rate.tax_rate_id} rate={rate} today={today} canEdit={canEdit} />
            ))}
          </List>
        )}
      </Shown>
      {canEdit && <AddRate sellers={sellers} today={today} />}
    </Section>
  );
}

function OneRate({ rate, today, canEdit }: { rate: Rate; today: string; canEdit: boolean }) {
  const texts = useMessages().productsPage;
  const language = useLanguage();
  const rateText = useRateText();
  const { tax_rate_id, name, from, until } = rate;
  const said = [
    rateText(rate),
    from > today ? texts.fromDay(dateText(from, language)) : '',
    until == null ? '' : texts.untilDay(dateText(until, language)),
  ];
  const actions = canEdit && (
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
  return <Item actions={actions}>{said.filter((one) => one !== '').join(' · ')}</Item>;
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
