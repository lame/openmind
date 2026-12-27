import type { Schemas } from '../../api/client.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField, TextField } from '../../parts/form.tsx';
import { Note, Row, Section } from '../../ui/page.tsx';

type Import = Schemas['ImportInfo'];

/** A step of the work that is explained before it is done. */
function Step({
  known,
  work,
  label,
  why,
  more,
}: {
  known: Import;
  work: Schemas['ImportWork'];
  label: string;
  why: string;
  more?: string | undefined;
}) {
  return (
    <OpenForm label={label}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/imports/run"
          submit={label}
          read={() => ({ import_id: known.import_id, work, visits_taken_when_booked: null })}
          onDone={close}
          more={cancel}
        >
          <Note>{why}</Note>
          {more !== undefined && (
            <Note>
              <strong>{more}</strong>
            </Note>
          )}
        </ActForm>
      )}
    </OpenForm>
  );
}

/** What can be done with what was read. */
export function GoOn({ known }: { known: Import }) {
  const texts = useMessages().importPage;
  const undo = <Step known={known} work="undo" label={texts.undo} why={texts.undoWhy} />;
  if (known.busy != null) {
    // A step that does not work must not keep anyone here.
    const isStuck = known.fault != null && known.busy !== 'undoing';
    return isStuck && <Section title={texts.next}>{undo}</Section>;
  }
  const isHere = known.state === 'applied';
  const gone = known.counts.filter(({ verdict }) => verdict === 'gone');
  const goes = gone.reduce((sum, { rows }) => sum + rows, 0);
  return (
    <Section title={texts.next}>
      <Row>
        {known.counts.length > 0 && (
          <Step
            known={known}
            work="apply"
            label={isHere ? texts.applyAgain : texts.apply}
            why={texts.applyWhy}
            more={goes > 0 ? texts.applyTakes(goes) : undefined}
          />
        )}
        {isHere && <ChangeOver known={known} />}
        {undo}
      </Row>
    </Section>
  );
}

function ChangeOver({ known }: { known: Import }) {
  const texts = useMessages().importPage;
  return (
    <OpenForm label={texts.cutOver}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/imports/cut-over"
          submit={texts.cutOver}
          read={(typed) => ({
            import_id: known.import_id,
            autopay_off_on: typed.maybe('autopay_off_on'),
            note: typed.maybe('note'),
          })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.cutOverWhy}</Note>
          <TextField
            name="autopay_off_on"
            type="date"
            label={texts.autopayOff}
            hint={texts.autopayOffHint}
          />
          <LongTextField name="note" label={texts.note} hint={texts.noteHint} />
        </ActForm>
      )}
    </OpenForm>
  );
}

/** Members whose card did not come along. They are asked for one after the move. */
export function MissingCards({ known }: { known: Import }) {
  const texts = useMessages().importPage;
  const language = useLanguage();
  if (known.without_card === 0 || known.state === 'open') {
    return null;
  }
  const canAsk = known.bills_wait && known.takes_cards;
  return (
    <Section title={texts.missingCards}>
      <Note>{texts.withoutCard(known.without_card)}</Note>
      {!known.takes_cards && <Note>{texts.noAccount}</Note>}
      {known.cards_asked_at != null && (
        <Note>{texts.cardsAsked(momentText(known.cards_asked_at, language))}</Note>
      )}
      {canAsk && (
        <Step known={known} work="ask_for_cards" label={texts.askCards} why={texts.askCardsWhy} />
      )}
    </Section>
  );
}

/** After the move, the first bills wait for a person. */
export function FirstBills({ known }: { known: Import }) {
  const texts = useMessages().importPage;
  return (
    known.bills_wait && (
      <Section title={texts.bills}>
        <Note>{texts.billsWhy}</Note>
        <Step known={known} work="start_billing" label={texts.startBilling} why={texts.billsWhy} />
      </Section>
    )
  );
}
