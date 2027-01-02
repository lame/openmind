import { Link } from '@tanstack/react-router';
import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { SelectField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Alert, Note, Section } from '../../ui/page.tsx';
import { StepList } from '../../ui/steps.tsx';
import { Direct } from './direct.tsx';
import { Files } from './files.tsx';
import { Names } from './names.tsx';
import { FirstBills, GoOn, MissingCards } from './go-on.tsx';
import { Practice } from './practice.tsx';
import { Report } from './report.tsx';

type Import = Schemas['ImportInfo'];
type Template = Schemas['ImportTemplate'];

/** Everything about bringing a studio over, from the first file to the first bills. */
export function ImportSettings() {
  const texts = useMessages().importPage;
  return (
    <Shown reading={useRead('/api/v1/imports/one')}>
      {({ import: known, templates }) =>
        known == null ? (
          <Section title={texts.title}>
            <Note>{texts.why}</Note>
            <WhileNew>
              <Start />
            </WhileNew>
          </Section>
        ) : (
          <>
            <Standing known={known} />
            {known.state === 'moved' ? (
              <>
                <Report known={known} />
                <MissingCards known={known} />
                <Doubles />
              </>
            ) : (
              <>
                <OneStage key={stageOf(known)} known={known} templates={templates} />
                <GoOn known={known} />
              </>
            )}
            <FirstBills known={known} />
          </>
        )
      }
    </Shown>
  );
}

/** How far it is. The server keeps all of it, so this follows from what is there. */
function stageOf(known: Import): number {
  if (known.state === 'applied') {
    return 3;
  }
  if (known.names.some(({ decision }) => decision === 'open')) {
    return 1;
  }
  return known.counts.length > 0 ? 2 : 0;
}

/** One stage of the move at a time. The next one opens by itself, and those before it can be seen again. */
function OneStage({ known, templates }: { known: Import; templates: readonly Template[] }) {
  const messages = useMessages();
  const texts = messages.importPage;
  const [at, setAt] = useState(stageOf(known));
  const isThere = [
    true,
    known.names.length > 0,
    known.counts.length > 0,
    known.state === 'applied',
  ];
  return (
    <>
      <StepList
        label={messages.steps.list}
        titles={texts.stages}
        at={at}
        canOpen={(stage) => isThere[stage] === true}
        onOpen={setAt}
      />
      {at === 0 && (
        <>
          <Direct known={known} />
          <Files known={known} templates={templates} />
        </>
      )}
      {at === 1 && <Names key={known.busy ?? 'waits'} known={known} />}
      {at === 2 && <Report known={known} />}
      {at === 3 && (
        <>
          <MissingCards known={known} />
          <Doubles />
          <Practice importId={known.import_id} />
        </>
      )}
    </>
  );
}

/** Some came twice, and some were here before. */
function Doubles() {
  const texts = useMessages().joiningPage;
  return (
    <Section title={texts.title}>
      <Note>{texts.why}</Note>
      <Link to="/clients/doubles">{texts.doubles}</Link>
    </Section>
  );
}

const SOURCES = ['mindbody', 'arketa', 'csv'] as const satisfies readonly Import['source'][];

/** A studio that takes bookings already cannot begin with another one's. */
function WhileNew({ children }: { children: ReactNode }) {
  const texts = useMessages().importPage;
  return (
    <Shown reading={useRead('/api/v1/company')}>
      {({ merchants }) =>
        merchants.some(({ state }) => state === 'setup') ? children : <Note>{texts.onlyOnce}</Note>
      }
    </Shown>
  );
}

function Start() {
  const texts = useMessages().importPage;
  return (
    <Shown reading={useRead('/api/v1/places')}>
      {({ items }) => (
        <ActForm
          path="/api/v1/imports/start"
          submit={texts.start}
          read={(typed) => ({
            studio_id: typed.text('studio_id'),
            source: SOURCES.find((one) => one === typed.text('source')) ?? 'csv',
          })}
        >
          <SelectField
            name="studio_id"
            label={texts.studio}
            choices={items.map(({ studio }) => [studio.studio_id, studio.name] as const)}
          />
          <SelectField
            name="source"
            label={texts.source}
            choices={SOURCES.map((one) => [one, texts.sources[one]] as const)}
          />
        </ActForm>
      )}
    </Shown>
  );
}

/** Where it stands, and what is going on now. */
function Standing({ known }: { known: Import }) {
  const texts = useMessages().importPage;
  // Some wait for a person. All others go away by themselves.
  const faults = new Map(Object.entries(texts.faults));
  const isPartly = known.live && known.state === 'applied';
  return (
    <Section title={`${texts.title}: ${texts.sources[known.source]}`}>
      <Note>{texts.states[isPartly ? 'partly' : known.state]}</Note>
      {isPartly && (
        <Note>{texts.stillFollow(known.follows.map((line) => texts.business[line]))}</Note>
      )}
      {known.busy != null && <p role="status">{texts.busy[known.busy]}</p>}
      {known.asked != null && <Note>{texts.asked(known.asked)}</Note>}
      {known.fault != null && <Alert>{faults.get(known.fault) ?? texts.fault}</Alert>}
    </Section>
  );
}
