import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Form, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useRules } from '../../parts/use-rules.ts';
import { Tick } from '../../ui/field.tsx';
import type { Typed } from '../../domain/typed.ts';
import { Note, Section } from '../../ui/page.tsx';

/** Whether the person wants texts about what they booked. Nothing where the studio sends none. */
export function OwnTexts() {
  return (
    <Shown reading={useRead('/api/v1/me/texts')}>
      {(mine) => mine.offered && <Choice mine={mine} />}
    </Shown>
  );
}

function Choice({ mine }: { mine: Schemas['MyTexts'] }) {
  const messages = useMessages();
  const texts = messages.textsPage;
  const acting = useAct('/api/v1/me/texts/set');
  const [isSaved, setIsSaved] = useState(false);
  const [isWanted, setIsWanted] = useState(mine.wanted);
  const read = (typed: Typed) =>
    isWanted ? { wanted: true, phone: typed.text('phone') } : { wanted: false, phone: null };
  const save = async (typed: Typed) => {
    const outcome = await acting.act(read(typed));
    setIsSaved(outcome.type === 'ok');
  };
  return (
    <Section title={texts.mine}>
      <p>{texts.mineWhy}</p>
      <Form
        acting={acting}
        submit={messages.save}
        check={useRules('/api/v1/me/texts/set', read)}
        onSend={(typed) => void save(typed)}
        onTyped={() => {
          setIsSaved(false);
        }}
      >
        <Tick name="wanted" label={texts.want} on={mine.wanted} onTick={setIsWanted} />
        {isWanted && (
          <TextField
            name="phone"
            type="tel"
            label={texts.phone}
            hint={texts.phoneHint}
            value={mine.phone ?? ''}
            autoComplete="tel"
          />
        )}
        {mine.stopped && <Note>{texts.stopped}</Note>}
        <Note>{texts.terms}</Note>
      </Form>
      <p role="status">{isSaved && messages.saved}</p>
    </Section>
  );
}
