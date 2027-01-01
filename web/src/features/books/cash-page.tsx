import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { type Cents, cents, minus, negated, plainOf, ZERO } from '../../domain/cents.ts';
import { momentText } from '../../domain/days.ts';
import { amountOf, moneyText } from '../../domain/money.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { SEES_SALES } from '../../parts/rights.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Page, Row, Section } from '../../ui/page.tsx';

type Drawer = Schemas['CashDrawer'];

/** What is in the cash drawer of a studio, and counting it. */
export function CashPage({
  studio,
  onStudio,
}: {
  studio: string | undefined;
  onStudio: (studio: string) => void;
}) {
  const texts = useMessages().booksPage;
  return (
    <Page title={texts.drawer}>
      <OpenStudio chosen={studio} may={SEES_SALES} alsoClosed onPick={onStudio}>
        {({ studio_id, time_zone }) => (
          <InStudio key={studio_id} studioId={studio_id} zone={time_zone} />
        )}
      </OpenStudio>
    </Page>
  );
}

function InStudio({ studioId, zone }: { studioId: string; zone: string }) {
  const texts = useMessages().booksPage;
  const language = useLanguage();
  const me = useMe();
  return (
    <Shown reading={useRead('/api/v1/money/cash', { studio_id: studioId })}>
      {(drawer) => (
        <>
          <p>{texts.shouldBe(moneyText(drawer.expected, drawer.currency, language))}</p>
          {can(me, 'sales.create', studioId) && (
            <Row>
              <Count studioId={studioId} drawer={drawer} />
            </Row>
          )}
          <Section title={texts.counts}>
            {drawer.items.length === 0 && <Note>{texts.neverCounted}</Note>}
            <List>
              {drawer.items.map((count) => (
                <OneCount
                  key={count.cash_count_id}
                  count={count}
                  currency={drawer.currency}
                  zone={zone}
                />
              ))}
            </List>
          </Section>
        </>
      )}
    </Shown>
  );
}

function OneCount({
  count,
  currency,
  zone,
}: {
  count: Drawer['items'][number];
  currency: string;
  zone: string;
}) {
  const texts = useMessages().booksPage;
  const language = useLanguage();
  const priced = (amount: Cents) => moneyText(amount, currency, language);
  const more = minus(count.counted, count.expected);
  const off = more > 0 ? texts.tooMuch(priced(more)) : texts.missing(priced(negated(more)));
  const said = [
    texts.was(priced(count.counted)),
    more === 0 ? texts.right : off,
    ...(count.banked > 0 ? [texts.toBank(priced(count.banked))] : []),
  ];
  return (
    <Item>
      {said.join(' · ')}
      <Note>
        {[momentText(count.at, language, zone), count.by_name, count.note]
          .filter((one) => one != null)
          .join(' · ')}
      </Note>
    </Item>
  );
}

function Count({ studioId, drawer }: { studioId: string; drawer: Drawer }) {
  const { currency } = drawer;
  const texts = useMessages().booksPage;
  const amount = (typed: Typed, name: string): Cents | null =>
    typed.text(name) === '' ? ZERO : amountOf(typed.text(name), currency);
  return (
    <OpenForm label={texts.count}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/money/cash/count"
          version={plainOf(drawer.expected)}
          needs={() => ['counted']}
          misfits={(typed) => ['counted', 'banked'].filter((name) => amount(typed, name) === null)}
          read={(typed, expected) => ({
            studio_id: studioId,
            expected: cents(expected),
            counted: amount(typed, 'counted') ?? ZERO,
            banked: amount(typed, 'banked') ?? ZERO,
            note: typed.maybe('note'),
          })}
          submit={texts.count}
          onDone={close}
          more={cancel}
        >
          <TextField name="counted" label={texts.counted(currency)} />
          <TextField name="banked" label={texts.banked(currency)} hint={texts.bankedHint} />
          <TextField name="note" label={texts.note} hint={texts.noteHint} />
        </ActForm>
      )}
    </OpenForm>
  );
}
