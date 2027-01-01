import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import type { Typed } from '../../domain/typed.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { useOwnLanguage } from '../../parts/company.ts';
import { SelectField, TextField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { OpenStudio } from '../../parts/own-studios.tsx';
import { usePassText } from '../../parts/passes.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Row, Section, Stack } from '../../ui/page.tsx';

type Pass = Schemas['PassInfo'];

export function PassesOf({ person, isHere }: { person: string; isHere: boolean }) {
  const messages = useMessages();
  const texts = messages.deskPage;
  const passText = usePassText();
  const me = useMe();
  const mayChange = can(me, 'passes.adjust');
  return (
    <Section title={texts.passes}>
      <Shown reading={useRead('/api/v1/people/passes', { person_id: person })}>
        {({ items }) =>
          items.length === 0 ? (
            <p>{texts.noPasses}</p>
          ) : (
            <List>
              {items.map((pass) => (
                <Item key={pass.pass_id} actions={mayChange && <Changes pass={pass} />}>
                  {passText(pass)}
                  {pass.state !== 'active' && (
                    <Note>
                      {pass.stopped
                        ? messages.bookingPage.stopped
                        : messages.bookingPage.passStates[pass.state]}
                    </Note>
                  )}
                </Item>
              ))}
            </List>
          )
        }
      </Shown>
      {/* What there is to give is in the list of the desk. */}
      {isHere && mayChange && can(me, 'sales.create') && <Give person={person} />}
    </Section>
  );
}

/** A pass of a membership follows the membership, and one that was taken away stays so. */
function Changes({ pass }: { pass: Pass }) {
  const texts = useMessages().heldPage;
  const name = inLanguage(pass.name, useLanguage(), useOwnLanguage()) ?? '';
  const { pass_id, state, of_membership, followed, stopped } = pass;
  if (of_membership || followed || state === 'void') {
    return null;
  }
  return (
    <>
      <ChangeVisits pass={pass} name={name} />
      {state === 'paused' && !stopped ? (
        <ActButton path="/api/v1/passes/unfreeze" input={{ pass_id }}>
          {texts.unfreeze}
        </ActButton>
      ) : (
        <ChangeLastDay pass={pass} name={name} />
      )}
      {state === 'active' && (
        <ActButton path="/api/v1/passes/freeze" input={{ pass_id }}>
          {texts.freeze}
        </ActButton>
      )}
      <TakeAway pass={pass} name={name} />
    </>
  );
}

/** Such as 2 or -1. Nothing at all is no change. */
const moreOf = (typed: Typed): number => {
  const text = typed.text('more');
  return /^-?\d{1,4}$/.test(text) ? Number(text) : 0;
};

function ChangeVisits({ pass, name }: { pass: Pass; name: string }) {
  const texts = useMessages().heldPage;
  const { pass_id } = pass;
  return (
    <OpenForm label={texts.visits} said={texts.visitsOf(name)} title={texts.visitsOf(name)}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/passes/visits"
          needs={() => ['more']}
          misfits={(typed) => (moreOf(typed) === 0 ? ['more'] : [])}
          read={(typed) => ({ pass_id, more: moreOf(typed) })}
          onDone={close}
          more={cancel}
        >
          <TextField name="more" label={texts.more} hint={texts.moreHint} />
        </ActForm>
      )}
    </OpenForm>
  );
}

function ChangeLastDay({ pass, name }: { pass: Pass; name: string }) {
  const texts = useMessages().heldPage;
  const { pass_id, until } = pass;
  return (
    <OpenForm label={texts.lastDay} said={texts.lastDayOf(name)} title={texts.lastDayOf(name)}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/passes/end-day"
          needs={() => ['until']}
          read={(typed) => ({ pass_id, until: typed.text('until') })}
          onDone={close}
          more={cancel}
        >
          <TextField name="until" type="date" label={texts.day} value={until ?? ''} />
        </ActForm>
      )}
    </OpenForm>
  );
}

function TakeAway({ pass, name }: { pass: Pass; name: string }) {
  const texts = useMessages().heldPage;
  const { pass_id } = pass;
  return (
    <OpenForm label={texts.takeAway} said={texts.takeAwayOf(name)} title={texts.takeAwayOf(name)}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/passes/end"
          submit={texts.takeAway}
          read={() => ({ pass_id })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.takeAwayWhy}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}

function Give({ person }: { person: string }) {
  const texts = useMessages().heldPage;
  const [studio, setStudio] = useState<string>();
  return (
    <OpenForm label={texts.give}>
      {(close, cancel) => (
        <OpenStudio chosen={studio} may={['sales.create']} onPick={setStudio}>
          {({ studio_id }) => (
            <GiveFrom
              key={studio_id}
              studioId={studio_id}
              person={person}
              close={close}
              cancel={cancel}
            />
          )}
        </OpenStudio>
      )}
    </OpenForm>
  );
}

/** Only a visit or a pack can be given. A membership has its own beginning. */
const CAN_GIVE: readonly Schemas['ProductTerms']['type'][] = ['drop_in', 'pack'];

function GiveFrom({
  studioId,
  person,
  close,
  cancel,
}: {
  studioId: string;
  person: string;
  close: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().heldPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  return (
    <Shown reading={useRead('/api/v1/desk/products', { studio_id: studioId })}>
      {({ items }) => {
        const offers = items.filter(({ terms }) => CAN_GIVE.includes(terms.type));
        const [first] = offers;
        return first === undefined ? (
          <Stack>
            <Note>{texts.nothingToGive}</Note>
            <Row>{cancel}</Row>
          </Stack>
        ) : (
          <ActForm
            path="/api/v1/passes/give"
            submit={texts.give}
            read={(typed) => ({ person_id: person, product_id: typed.text('product_id') })}
            onDone={close}
            more={cancel}
          >
            <Note>{texts.giveWhy}</Note>
            <SelectField
              name="product_id"
              label={texts.what}
              value={first.product_id}
              choices={offers.map(({ product_id, copy }) => [
                product_id,
                inLanguage(copy, language, own)?.name ?? '',
              ])}
            />
          </ActForm>
        );
      }}
    </Shown>
  );
}
