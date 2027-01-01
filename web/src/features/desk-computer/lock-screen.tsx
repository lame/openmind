import { type ReactNode, useEffect, useRef, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { Form, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { useRules } from '../../parts/use-rules.ts';
import { Button, Note, Page, Row, Stack } from '../../ui/page.tsx';
import style from './lock-screen.module.css';

type Computer = NonNullable<Schemas['Desk']['computer']>;
type DeskPerson = Schemas['DeskPerson'];

const DIGITS = 6;

/** What a computer of the desk shows while nobody is at it. */
export function LockScreen({
  onIn,
  signIn,
}: {
  onIn: () => void;
  /** Every other way to come in. */
  signIn: ReactNode;
}) {
  const messages = useMessages();
  const reading = useRead('/api/v1/auth/desk');
  return (
    <Shown reading={reading}>
      {({ computer }) =>
        computer == null ? (
          // The studio ended it meanwhile.
          <Page title={messages.signInPage.title}>{signIn}</Page>
        ) : (
          <Page title={computer.name}>
            <Door computer={computer} signIn={signIn} onIn={onIn} onRefused={reading.again} />
          </Page>
        )
      }
    </Shown>
  );
}

function Door({
  computer,
  signIn,
  onIn,
  onRefused,
}: {
  computer: Computer;
  signIn: ReactNode;
  onIn: () => void;
  onRefused: () => void;
}) {
  const texts = useMessages().deskComputersPage;
  const { people, shut } = computer;
  const takesPins = people.length > 0 && !shut;
  const [isOther, setIsOther] = useState(false);
  if (takesPins && !isOther) {
    return (
      <Stack>
        <Names people={people} onIn={onIn} onRefused={onRefused} />
        <Row>
          <Button
            quiet
            onPress={() => {
              setIsOther(true);
            }}
          >
            {texts.other}
          </Button>
        </Row>
      </Stack>
    );
  }
  return (
    <>
      {shut && <Note urgent>{texts.shut}</Note>}
      {!shut && people.length === 0 && <Note>{texts.noPins}</Note>}
      {signIn}
      {takesPins && (
        <Button
          quiet
          onPress={() => {
            setIsOther(false);
          }}
        >
          {texts.back}
        </Button>
      )}
    </>
  );
}

function Names({
  people,
  onIn,
  onRefused,
}: {
  people: readonly DeskPerson[];
  onIn: () => void;
  onRefused: () => void;
}) {
  const texts = useMessages().deskComputersPage;
  const [picked, setPicked] = useState(people.length === 1 ? people[0]?.person_id : undefined);
  const person = people.find(({ person_id }) => person_id === picked);
  return (
    <div>
      <h2>{texts.who}</h2>
      <div className={style['names']}>
        <Row>
          {people.map(({ person_id, name }) => (
            <Button
              key={person_id}
              quiet
              on={person_id === picked}
              onPress={() => {
                setPicked(person_id);
              }}
            >
              {name}
            </Button>
          ))}
        </Row>
      </div>
      {person !== undefined && (
        <Pin key={person.person_id} person={person} onIn={onIn} onRefused={onRefused} />
      )}
    </div>
  );
}

/** It is sent with the last digit, so nobody has to press anything more. */
function Pin({
  person: { person_id, name },
  onIn,
  onRefused,
}: {
  person: DeskPerson;
  onIn: () => void;
  onRefused: () => void;
}) {
  const texts = useMessages().deskComputersPage;
  const coming = useAct('/api/v1/auth/desk/unlock');
  const [tries, setTries] = useState(0);
  const place = useRef<HTMLDivElement>(null);
  useEffect(() => {
    place.current?.querySelector('input')?.focus();
  }, [tries]);
  const send = async (pin: string) => {
    const outcome = await coming.act({ person_id, pin });
    if (outcome.type === 'ok') {
      onIn();
    } else {
      setTries((before) => before + 1);
      onRefused();
    }
  };
  return (
    <div ref={place}>
      <Form
        key={tries}
        acting={coming}
        submit={texts.comeIn}
        check={useRules('/api/v1/auth/desk/unlock', (typed) => ({
          person_id,
          pin: typed.text('pin'),
        }))}
        onSend={(typed) => void send(typed.text('pin'))}
      >
        <TextField
          name="pin"
          label={texts.pinOf(name)}
          // No password of this browser: it must not offer to keep it for the next person.
          type="password"
          inputMode="numeric"
          autoComplete="one-time-code"
          onType={(text) => {
            if (text.trim().length === DIGITS && !coming.busy) {
              place.current?.querySelector('form')?.requestSubmit();
            }
          }}
        />
      </Form>
    </div>
  );
}
