import { type ReactNode, useState } from 'react';
import { useReadIf } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { CopyButton } from '../../parts/copy-button.tsx';
import { SelectField } from '../../parts/form.tsx';
import { can, useMe } from '../../parts/me.ts';
import { Button, Code, Item, List, Note, Section } from '../../ui/page.tsx';
import type { Place } from './steps-form.tsx';
import { useWords } from './words.ts';

/** Addresses that turn the flag on or off when another service calls them. */
export function Triggers({ place }: { place: Place }) {
  const { flag, environment } = place;
  const { texts, moment } = useWords(flag);
  const mayMake = can(useMe(), 'marketing.approve');
  const { outcome } = useReadIf(mayMake, '/api/v1/flags/triggers');
  const all = outcome?.type === 'ok' ? outcome.value.items : [];
  const here = all.filter(
    (one) =>
      one.key === flag.key && one.environment === environment && typeof one.ended_at !== 'string',
  );
  if (!mayMake) {
    return null;
  }
  return (
    <Section title={texts.triggers}>
      <Note>{texts.triggersMean}</Note>
      <List>
        {here.map(({ flag_trigger_id, turns_on, made_at, made_by_name, used_at, uses }) => (
          <Item
            key={flag_trigger_id}
            actions={
              <ActButton path="/api/v1/flags/triggers/remove" input={{ flag_trigger_id }}>
                {texts.endTrigger}
              </ActButton>
            }
          >
            {turns_on ? texts.proposed.kinds.turn_on : texts.proposed.kinds.turn_off}
            <Note>
              {[
                texts.madeBy(made_by_name),
                moment(made_at),
                typeof used_at === 'string'
                  ? texts.usedTimes(uses, moment(used_at))
                  : texts.neverUsed,
              ].join(' · ')}
            </Note>
          </Item>
        ))}
      </List>
      <OpenForm label={texts.makeTrigger}>
        {(close, cancel) => <MakeTrigger place={place} close={close} cancel={cancel} />}
      </OpenForm>
    </Section>
  );
}

function MakeTrigger({
  place: { flag, environment },
  close,
  cancel,
}: {
  place: Place;
  close: () => void;
  cancel: ReactNode;
}) {
  const messages = useMessages();
  const texts = messages.flagsPage;
  const [address, setAddress] = useState<string>();
  if (address !== undefined) {
    return (
      <>
        <p>{texts.triggerOnce}</p>
        <Code>{address}</Code>
        <CopyButton text={address} label={texts.copyAddress} />
        <Button quiet onPress={close}>
          {messages.close}
        </Button>
      </>
    );
  }
  return (
    <ActForm
      path="/api/v1/flags/triggers/create"
      submit={texts.makeTrigger}
      read={(typed) => ({ key: flag.key, environment, turns_on: typed.text('does') === 'on' })}
      onDone={({ address: made }) => {
        setAddress(made);
      }}
      more={cancel}
    >
      <SelectField
        name="does"
        label={texts.triggerDoes}
        choices={[
          ['off', texts.proposed.kinds.turn_off],
          ['on', texts.proposed.kinds.turn_on],
        ]}
      />
    </ActForm>
  );
}
