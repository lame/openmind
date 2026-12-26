import { useLocation } from '@tanstack/react-router';
import { useEffect, useRef } from 'react';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { Badge, Code, Entry, Note, Row } from '../../ui/page.tsx';
import { type Info, type InForce, inForce, type Place } from './variable-place.ts';

/** One variable at one place: what counts there, who set it, and how to change that. */
export function OneVariable({ info, place }: { info: Info; place: Place }) {
  const texts = useMessages().variablesPage;
  const isAsked = useLocation().hash === info.name;
  const title = useRef<HTMLElement>(null);
  useEffect(() => {
    // A link to one of them, from where it is used.
    if (isAsked) {
      title.current?.scrollIntoView({ block: 'center' });
    }
  }, [isAsked]);
  const now = inForce(info, place);
  return (
    <Entry
      actions={
        <>
          <SetForm info={info} place={place} isThere={now.from === 'here'} />
          {now.from === 'here' && <RemoveForm info={info} place={place} />}
        </>
      }
    >
      <Row>
        <strong ref={title}>{info.name}</strong>
        <State now={now} />
        {info.is_secret && <Badge>{texts.secret}</Badge>}
      </Row>
      <Note>{texts.about[info.name]}</Note>
      <ShownValue info={info} now={now} />
    </Entry>
  );
}

function State({ now }: { now: InForce }) {
  const texts = useMessages().variablesPage;
  if ('value' in now && !now.value.works) {
    return <Badge look="bad">{texts.broken}</Badge>;
  }
  const look = now.from === 'here' ? { look: 'good' as const } : {};
  return <Badge {...look}>{texts.from[now.from]}</Badge>;
}

function ShownValue({ info, now }: { info: Info; now: InForce }) {
  const texts = useMessages().variablesPage;
  const language = useLanguage();
  if (now.from === 'nowhere') {
    return <Note>{texts.without[info.name]}</Note>;
  }
  if (now.from === 'cloudflare') {
    return <p>{now.text === null ? <Hidden /> : <Code>{now.text}</Code>}</p>;
  }
  const { value, works, changed_at, changed_by } = now.value;
  return (
    <>
      <p>{works ? value == null ? <Hidden /> : <Code>{value}</Code> : texts.brokenWhy}</p>
      <Note>{texts.changed(changed_by, momentText(changed_at, language))}</Note>
    </>
  );
}

/** The dots say nothing, not even how long it is. */
function Hidden() {
  const texts = useMessages().variablesPage;
  return (
    <>
      <span aria-hidden>••••••••</span> {texts.isHidden}
    </>
  );
}

function SetForm({ info, place, isThere }: { info: Info; place: Place; isThere: boolean }) {
  const texts = useMessages().variablesPage;
  const { name, is_secret } = info;
  const label = isThere ? texts.change : texts.set;
  const now = inForce(info, place);
  const known = now.from === 'here' ? (now.value.value ?? undefined) : undefined;
  const where = place.of === 'deployment' ? place.name : texts.places[place.of];
  return (
    <OpenForm label={label} said={`${label} ${name}`} title={`${name} · ${where}`}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/variables/save"
          read={(typed) => ({ name, place, value: typed.text('value') })}
          needs={() => ['value']}
          onDone={close}
          more={cancel}
        >
          <TextField
            name="value"
            type={is_secret ? 'password' : 'text'}
            label={texts.value}
            hint={texts.hints[name]}
            value={known}
            autoComplete="off"
          />
          {is_secret && <Note>{texts.sealed}</Note>}
          <Note>{texts.when[place.of]}</Note>
        </ActForm>
      )}
    </OpenForm>
  );
}

function RemoveForm({ info, place }: { info: Info; place: Place }) {
  const messages = useMessages();
  const texts = messages.variablesPage;
  const { name } = info;
  return (
    <OpenForm label={messages.remove} said={`${messages.remove} ${name}`} title={name}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/variables/remove"
          read={() => ({ name, place })}
          submit={messages.remove}
          onDone={close}
          more={cancel}
        >
          <p>{texts.removeWhy[place.of]}</p>
        </ActForm>
      )}
    </OpenForm>
  );
}
