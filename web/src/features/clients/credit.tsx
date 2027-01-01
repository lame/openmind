import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { type Cents, negated, ZERO } from '../../domain/cents.ts';
import { amountOf } from '../../domain/money.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { CreditList } from '../../parts/credit.tsx';
import { TextField } from '../../parts/form.tsx';
import { can, type Permission, useMe } from '../../parts/me.ts';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { SEES_SALES } from '../../parts/rights.ts';
import { Shown } from '../../parts/shown.tsx';
import { Note, Row, Section } from '../../ui/page.tsx';

/** What a client has to spend, for who may see sales, and ways to change it. */
export function CreditOf({ person, isHere }: { person: string; isHere: boolean }) {
  const texts = useMessages().creditPage;
  const me = useMe();
  if (!SEES_SALES.some((one) => can(me, one))) {
    return null;
  }
  return (
    <Section title={texts.title}>
      <Has person={person} />
      <Row>
        {isHere && can(me, 'sales.create') && (
          <AtStudio label={texts.useCard} may="sales.create">
            {(studio, asked) => <UseCard studio={studio} person={person} {...asked} />}
          </AtStudio>
        )}
        {isHere && can(me, 'money.refund') && (
          <AtStudio label={texts.change} may="money.refund">
            {(studio, asked) => <Change studio={studio} person={person} {...asked} />}
          </AtStudio>
        )}
      </Row>
    </Section>
  );
}

function Has({ person }: { person: string }) {
  const texts = useMessages().creditPage;
  return (
    <Shown reading={useRead('/api/v1/people/credit', { person_id: person })}>
      {({ items }) =>
        items.length === 0 ? <Note>{texts.none}</Note> : <CreditList items={items} />
      }
    </Shown>
  );
}

type Studio = Schemas['StudioInfo'];
interface Asked {
  readonly close: () => void;
  readonly cancel: ReactNode;
}

/** A form for one of the studios where the reader may do this. */
function AtStudio({
  label,
  may,
  children,
}: {
  label: string;
  may: Permission;
  children: (studio: Studio, asked: Asked) => ReactNode;
}) {
  const [picked, setPicked] = useState<string>();
  return (
    <OpenForm label={label}>
      {(close, cancel) => (
        <OpenStudio chosen={picked} may={[may]} onPick={setPicked}>
          {(studio) => children(studio, { close, cancel })}
        </OpenStudio>
      )}
    </OpenForm>
  );
}

interface AtOne extends Asked {
  readonly studio: Studio;
  readonly person: string;
}

function UseCard({ studio, person, close, cancel }: AtOne) {
  const texts = useMessages().creditPage;
  return (
    <ActForm
      path="/api/v1/desk/gift-card/use"
      submit={texts.useCard}
      needs={() => ['code']}
      read={(typed) => ({
        studio_id: studio.studio_id,
        person_id: person,
        code: typed.text('code'),
      })}
      onDone={close}
      more={cancel}
    >
      <Note>{texts.useWhy}</Note>
      <TextField name="code" label={texts.code} hint={texts.codeHint} autoComplete="off" />
    </ActForm>
  );
}

/** Such as "20" or "-5.50". */
function changeOf(text: string, currency: string): Cents {
  const isLess = text.startsWith('-');
  const amount = amountOf(isLess ? text.slice(1) : text, currency) ?? ZERO;
  return isLess ? negated(amount) : amount;
}

function Change({ studio, person, close, cancel }: AtOne) {
  const texts = useMessages().creditPage;
  const { studio_id } = studio;
  // The drawer knows in what the studio counts its money.
  const reading = useRead('/api/v1/money/cash', { studio_id });
  return (
    <Shown reading={reading}>
      {({ currency }) => (
        <ActForm
          path="/api/v1/money/credit"
          needs={() => ['amount', 'note']}
          misfits={(typed) => (changeOf(typed.text('amount'), currency) === 0 ? ['amount'] : [])}
          read={(typed) => ({
            studio_id,
            person_id: person,
            amount: changeOf(typed.text('amount'), currency),
            note: typed.text('note'),
          })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.changeWhy}</Note>
          <TextField name="amount" label={texts.amount(currency)} hint={texts.amountHint} />
          <TextField name="note" label={texts.note} />
        </ActForm>
      )}
    </Shown>
  );
}
