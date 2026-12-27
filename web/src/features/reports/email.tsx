import { useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Failed } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Select } from '../../ui/field.tsx';
import { Note, Row, Section } from '../../ui/page.tsx';
import type { OneStudio } from './facts.ts';

type Wish = Required<Schemas['ReportEmail']>;
const EVERY = ['week', 'month'] as const;

/** Whether the reader gets the numbers by email. */
export function EmailChoice({ studios }: { studios: readonly OneStudio[] }) {
  const texts = useMessages().reportsPage;
  return (
    <Section title={texts.byEmail}>
      <Note>{texts.byEmailWhy}</Note>
      <Shown isQuiet reading={useRead('/api/v1/me/report-email')}>
        {({ every = null, studio_id = null }) => (
          <Choose wish={{ every, studio_id }} studios={studios} />
        )}
      </Shown>
    </Section>
  );
}

function Choose({ wish, studios }: { wish: Wish; studios: readonly OneStudio[] }) {
  const texts = useMessages().reportsPage;
  const acting = useAct('/api/v1/me/report-email/set');
  const [chosen, setChosen] = useState(wish);
  const [refusals, setRefusals] = useState(0);
  const fields = useRef<HTMLDivElement>(null);
  // The fields were drawn anew, and the keyboard was in one of them.
  useEffect(() => {
    if (refusals > 0) {
      fields.current?.querySelector('select')?.focus();
    }
  }, [refusals]);
  const choose = async (next: Wish) => {
    setChosen(next);
    const { type } = await acting.act(next);
    if (type !== 'ok') {
      // It is still as it was, so it must not look saved.
      setChosen(chosen);
      setRefusals((before) => before + 1);
    }
  };
  return (
    <>
      <div ref={fields}>
        <Row key={refusals}>
          <Select
            name="every"
            label={texts.howOften}
            value={chosen.every ?? ''}
            choices={[
              ['', texts.everyNever],
              ...EVERY.map((one) => [one, texts.every[one]] as const),
            ]}
            onPick={(picked) => {
              void choose({ ...chosen, every: EVERY.find((one) => one === picked) ?? null });
            }}
          />
          {studios.length > 1 && chosen.every !== null && (
            <Select
              name="email_studio"
              label={texts.emailStudio}
              value={chosen.studio_id ?? ''}
              choices={[
                ['', texts.allStudios],
                ...studios.map(({ studio_id, name }) => [studio_id, name] as const),
              ]}
              onPick={(studio) => {
                void choose({ ...chosen, studio_id: studio === '' ? null : studio });
              }}
            />
          )}
        </Row>
      </div>
      <Failed failure={acting.failure} />
    </>
  );
}
