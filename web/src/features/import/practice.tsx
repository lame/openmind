import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { dateText, momentText } from '../../domain/days.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button, Item, List, Note, Section } from '../../ui/page.tsx';
import { Table } from '../../ui/table.tsx';
import { Answers } from './answers.tsx';

type Practised = Schemas['Practice'];
type Difference = Schemas['PracticeDifference'];
type Answer = Schemas['PracticeAnswer'];

/** What our rules would have done with what the old system did. */
export function Practice({ importId }: { importId: string }) {
  const texts = useMessages().practicePage;
  const [before, setBefore] = useState<string>();
  const about = { import_id: importId, ...(before !== undefined && { before }) };
  return (
    <Section title={texts.title}>
      <Note>{texts.why}</Note>
      <Shown reading={useRead('/api/v1/imports/practice', about)}>
        {(known) => (
          <>
            {known.lines.length === 0 ? (
              <Note>{texts.none}</Note>
            ) : (
              <>
                <Lines known={known} />
                {known.differences.length > 0 && <h3>{texts.differences}</h3>}
                <List>
                  {known.differences.map((one) => (
                    <OneDifference
                      key={`${one.question}-${one.part}-${one.outside_id}`}
                      {...{ importId, known, one }}
                    />
                  ))}
                </List>
                {known.next != null && (
                  <Button
                    quiet
                    onPress={() => {
                      setBefore(known.next ?? undefined);
                    }}
                  >
                    {texts.more}
                  </Button>
                )}
              </>
            )}
            <Answers importId={importId} answers={known.answers} timeZone={known.time_zone} />
          </>
        )}
      </Shown>
    </Section>
  );
}

function Lines({ known }: { known: Practised }) {
  const texts = useMessages().practicePage;
  const language = useLanguage();
  const { line, asked, differ, open, since, last } = texts.heads;
  const when = (at: string): string => momentText(at, language, known.time_zone);
  return (
    <Table
      heads={[line, asked, differ, open, since, last]}
      rows={known.lines.map((one) => ({
        id: one.line,
        cells: [
          texts.lines[one.line],
          one.asked,
          one.differ,
          one.unexplained,
          when(one.since),
          one.last_unexplained_at == null ? texts.never : when(one.last_unexplained_at),
        ],
      }))}
    />
  );
}

function OneDifference({
  importId,
  known,
  one,
}: {
  importId: string;
  known: Practised;
  one: Difference;
}) {
  const texts = useMessages().practicePage;
  const language = useLanguage();
  const say = useAnswer(known);
  const when = (at: string): string => momentText(at, language, known.time_zone);
  const what = [
    one.person_name,
    `${texts.questions[one.question]} ${when(one.at)}`,
    one.service_name != null &&
      one.starts_at != null &&
      texts.forClass(one.service_name, when(one.starts_at)),
  ];
  return (
    <Item actions={<Explain importId={importId} one={one} />}>
      {what.filter(Boolean).join(' · ')}
      <Note>
        {texts.theirs}: {say(one.theirs)}
      </Note>
      <Note>
        {texts.ours}: {say(one.ours)}
      </Note>
      {one.note != null && (
        <Note>{one.noted_by == null ? one.note : `${one.note} (${one.noted_by})`}</Note>
      )}
    </Item>
  );
}

/** Turns an answer of either side into words. */
function useAnswer(known: Practised): (answer: Answer) => string {
  const texts = useMessages().practicePage;
  const language = useLanguage();
  const pass = ({ name, last_day }: Schemas['PaidWith']): string => {
    const said = inLanguage(name, language, undefined) ?? '';
    return last_day == null ? said : texts.lastDay(said, dateText(last_day, language));
  };
  return (answer) => {
    switch (answer.type) {
      case 'booked':
        return answer.paid_with == null
          ? texts.bookedWithout
          : texts.bookedWith(pass(answer.paid_with));
      case 'waits':
        return texts.waits;
      case 'refused':
        return texts.refused[answer.why];
      case 'cancelled_in_time':
        return texts.cancelledInTime;
      case 'cancelled_late':
        return texts.cancelledLate;
      case 'cannot_cancel':
        return texts.cannotCancel;
      case 'next_bill':
        return texts.nextBill(
          moneyText(answer.amount, known.currency, language),
          dateText(answer.on, language),
        );
    }
  };
}

function Explain({ importId, one }: { importId: string; one: Difference }) {
  const texts = useMessages().practicePage;
  const label = one.note == null ? texts.explain : texts.change;
  return (
    <OpenForm label={label} said={`${label}: ${one.person_name}, ${texts.questions[one.question]}`}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/imports/practice/explain"
          submit={texts.save}
          read={(typed) => ({
            import_id: importId,
            question: one.question,
            part: one.part,
            outside_id: one.outside_id,
            note: typed.maybe('note'),
          })}
          onDone={close}
          more={cancel}
        >
          <Note>{texts.explainWhy}</Note>
          <LongTextField
            name="note"
            label={texts.note}
            hint={texts.noteHint}
            value={one.note ?? undefined}
          />
        </ActForm>
      )}
    </OpenForm>
  );
}
