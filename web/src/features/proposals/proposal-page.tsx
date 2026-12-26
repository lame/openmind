import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { explain } from '../../i18n/explain.ts';
import { ActButton } from '../../parts/act.tsx';
import { Failed } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Alert, Button, Facts, Page, Row, Section } from '../../ui/page.tsx';
import { actionText, factsOf, type Reader } from './facts.ts';
import { Origin } from './proposals-page.tsx';

type Info = Schemas['ChangeSetInfo'];
type Change = Schemas['ChangePreview'];

/** What was proposed, change by change, and the two ways to answer. */
export function ProposalPage({ id }: { id: string }) {
  const messages = useMessages();
  const language = useLanguage();
  const reading = useRead('/api/v1/change-sets/one', { change_set_id: id });
  const { outcome } = reading;
  return (
    <Page title={outcome?.type === 'ok' ? outcome.value.title : messages.proposalsPage.title}>
      <Shown reading={reading}>
        {(info) => (
          <>
            <Origin line={info} />
            {info.state === 'open' && <p>{messages.proposalsPage.nothingYet}</p>}
            {info.changes.map((change, at) => (
              <OneChange
                // The order is part of what was proposed, and never changes.
                key={`${String(at)} ${change.action}`}
                number={at + 1}
                change={change}
                reader={{ messages, language, names: info.names, currency: info.currency ?? null }}
              />
            ))}
            {info.state === 'open' && <Decide info={info} again={reading.again} />}
          </>
        )}
      </Shown>
    </Page>
  );
}

function OneChange({ number, change, reader }: { number: number; change: Change; reader: Reader }) {
  const texts = reader.messages.proposalsPage;
  const { sessions, problem, happens } = change;
  const { SessionChanged: changed = 0, SessionNotMade: leftOut = 0 } = happens;
  return (
    <Section title={`${String(number)}. ${actionText(change.action, reader)}`}>
      <Facts facts={factsOf(change, reader)} />
      {sessions > 0 && <p>{texts.addsSessions(sessions)}</p>}
      {sessions < 0 && <p>{texts.takesSessions(-sessions)}</p>}
      {changed > 0 && <p>{texts.changesSessions(changed)}</p>}
      {leftOut > 0 && <p>{texts.leavesOut(leftOut)}</p>}
      <CancelsPosts change={change} />
      {problem != null && <Alert>{explain({ type: 'problem', problem }, reader.language)}</Alert>}
    </Section>
  );
}

/** What goes with a channel, which the change itself does not name. */
function CancelsPosts({ change: { action, happens } }: { change: Change }) {
  const texts = useMessages().proposalsPage;
  const count = happens['PostChanged'] ?? 0;
  return action === 'archive_channel' && count > 0 ? <p>{texts.cancelsPosts(count)}</p> : null;
}

function Decide({ info, again }: { info: Info; again: () => void }) {
  const texts = useMessages().proposalsPage;
  const applying = useAct('/api/v1/change-sets/apply');
  const { change_set_id, preview_hash } = info;
  const apply = async (hash: string) => {
    const outcome = await applying.act({ change_set_id, preview_hash: hash });
    if (outcome.type === 'problem') {
      // It shows what stands in the way now.
      again();
    }
  };
  const { failure } = applying;
  const hasChanged = failure?.type === 'problem' && failure.problem.code === 'changed_meanwhile';
  return (
    <Section title={texts.states.open}>
      {preview_hash == null && <Alert>{texts.notPossible}</Alert>}
      {hasChanged ? <Alert>{texts.changedSince}</Alert> : <Failed failure={failure} />}
      <Row>
        {preview_hash != null && (
          <Button busy={applying.busy} onPress={() => void apply(preview_hash)}>
            {texts.apply}
          </Button>
        )}
        <ActButton path="/api/v1/change-sets/refuse" input={{ change_set_id }}>
          {texts.refuse}
        </ActButton>
      </Row>
    </Section>
  );
}
