import { useState } from 'react';
import { useAct } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { Form, TextField } from '../../parts/form.tsx';
import type { Me } from '../../parts/me.ts';
import { useRules } from '../../parts/use-rules.ts';
import { Note, Section } from '../../ui/page.tsx';

/** The PIN for the computers of the desk. */
export function DeskPin({ me }: { me: Me }) {
  const messages = useMessages();
  const texts = messages.deskComputersPage;
  const acting = useAct('/api/v1/auth/desk/pin/set');
  const [saved, setSaved] = useState(0);
  const save = async (pin: string) => {
    const outcome = await acting.act({ pin });
    if (outcome.type === 'ok') {
      setSaved((times) => times + 1);
    }
  };
  const remove = (
    <ActButton path="/api/v1/auth/desk/pin/remove" input={{}}>
      {texts.removePin}
    </ActButton>
  );
  return (
    <Section title={texts.pinTitle}>
      <Note>{texts.pinWhy}</Note>
      {me.has_desk_pin && <p>{texts.hasPin}</p>}
      <Form
        key={saved}
        acting={acting}
        submit={me.has_desk_pin ? texts.changePin : texts.savePin}
        check={useRules('/api/v1/auth/desk/pin/set', (typed) => ({ pin: typed.text('pin') }))}
        onSend={(typed) => void save(typed.text('pin'))}
        more={me.has_desk_pin && remove}
      >
        <TextField
          name="pin"
          required
          label={texts.newPin}
          hint={texts.pinHint}
          type="password"
          inputMode="numeric"
          autoComplete="one-time-code"
        />
      </Form>
      {saved > 0 && <p role="status">{messages.saved}</p>}
    </Section>
  );
}
