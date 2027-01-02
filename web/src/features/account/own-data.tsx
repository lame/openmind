import type { ReactNode } from 'react';
import { useState } from 'react';
import type {
  Api,
  Failure,
  Outcome,
  ReadAnswer,
  ReadInput,
  ReadPath,
  Schemas,
} from '../../api/client.ts';
import { useApi } from '../../api/context.ts';
import { useRead } from '../../api/hooks.ts';
import { dayIn } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import { OpenForm } from '../../parts/act.tsx';
import { EraseForm } from '../../parts/erasing.tsx';
import { Failed } from '../../parts/form.tsx';
import type { Me } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Note, Section } from '../../ui/page.tsx';

type Getter = <Path extends ReadPath>(
  path: Path,
  ...input: ReadInput<Path>
) => Promise<ReadAnswer<Path> | undefined>;

interface Taking {
  readonly get: Getter;
  readonly failure: () => Failure | undefined;
}

/** Reads one part after another, and stops at the first failure. */
function taking(api: Api): Taking {
  let failure: Failure | undefined;
  async function get<Path extends ReadPath>(
    path: Path,
    ...input: ReadInput<Path>
  ): Promise<ReadAnswer<Path> | undefined> {
    if (failure !== undefined) {
      return undefined;
    }
    const outcome = await api.read(path, ...input);
    if (outcome.type !== 'ok') {
      failure = outcome;
      return undefined;
    }
    return outcome.value;
  }
  return { get, failure: () => failure };
}

async function withSigned(get: Getter, forms: Schemas['MyForms'] | undefined) {
  if (forms === undefined) {
    return undefined;
  }
  const signed: (Schemas['SignedForm'] & { filled: Schemas['FilledForm'] })[] = [];
  for (const one of forms.signed) {
    const filled = await get('/api/v1/me/forms/one', { form_answer_id: one.form_answer_id });
    if (filled === undefined) {
      return undefined;
    }
    signed.push({ ...one, filled });
  }
  return { ...forms, signed };
}

async function readMine(get: Getter) {
  const me = await get('/api/v1/me');
  const family = await get('/api/v1/me/family');
  const photos = await get('/api/v1/me/photos');
  const bookings = await get('/api/v1/me/bookings');
  const passes = await get('/api/v1/me/passes');
  const memberships = await get('/api/v1/me/memberships');
  const orders = await get('/api/v1/me/orders');
  const credit = await get('/api/v1/me/credit');
  const bills = await get('/api/v1/me/bills');
  const forms = await withSigned(get, await get('/api/v1/me/forms'));
  const places = await get('/api/v1/me/places');
  const requests = await get('/api/v1/me/requests');
  const standingTimes = await get('/api/v1/me/standing-times');
  const reminders = await get('/api/v1/me/reminders');
  const consents = await get('/api/v1/me/consents');
  const texts = await get('/api/v1/me/texts');
  const referrals = await get('/api/v1/me/referrals');
  const favorites = await get('/api/v1/me/favorites');
  return {
    me,
    family,
    photos,
    bookings,
    passes,
    memberships,
    orders,
    credit,
    bills,
    forms,
    places,
    requests,
    standing_times: standingTimes,
    reminders,
    consents,
    texts,
    referrals,
    favorites,
  };
}

async function readForPerson(get: Getter, personId: string) {
  const bookings = await get('/api/v1/me/bookings', { person_id: personId });
  const passes = await get('/api/v1/me/passes', { person_id: personId });
  const memberships = await get('/api/v1/me/memberships', { person_id: personId });
  const orders = await get('/api/v1/me/orders', { person_id: personId });
  const forms = await withSigned(get, await get('/api/v1/me/forms', { person_id: personId }));
  const places = await get('/api/v1/me/places', { person_id: personId });
  const requests = await get('/api/v1/me/requests', { person_id: personId });
  const standingTimes = await get('/api/v1/me/standing-times', { person_id: personId });
  const reminders = await get('/api/v1/me/reminders', { person_id: personId });
  return {
    bookings,
    passes,
    memberships,
    orders,
    forms,
    places,
    requests,
    standing_times: standingTimes,
    reminders,
  };
}

type PersonData = Awaited<ReturnType<typeof readForPerson>>;
type FileData = Awaited<ReturnType<typeof readMine>> & {
  people: Readonly<Record<string, PersonData>>;
};

async function gather(api: Api): Promise<Outcome<FileData>> {
  const { get, failure } = taking(api);
  const mine = await readMine(get);
  const people: Record<string, PersonData> = {};
  for (const one of mine.family?.items ?? []) {
    people[one.person_id] = await readForPerson(get, one.person_id);
  }
  const failed = failure();
  if (failed !== undefined) {
    return failed;
  }
  return { type: 'ok', value: { ...mine, people } };
}

/** The data of the person signed in, as one file to take along, and erasing it. */
export function OwnData({ me, onSignedOut }: { me: Me; onSignedOut: () => void }) {
  const texts = useMessages().erasingPage;
  return (
    <Section title={texts.ownTitle}>
      <Download />
      <OpenForm label={texts.deleteMine}>
        {(close, cancel) => (
          <EraseMine name={fullName(me)} close={close} cancel={cancel} onSignedOut={onSignedOut} />
        )}
      </OpenForm>
    </Section>
  );
}

function Download() {
  const texts = useMessages().erasingPage;
  const api = useApi();
  const platform = usePlatform();
  const [busy, setBusy] = useState(false);
  const [failure, setFailure] = useState<Failure>();
  const [isDone, setIsDone] = useState(false);
  const download = async () => {
    setBusy(true);
    setFailure(undefined);
    setIsDone(false);
    const outcome = await gather(api);
    if (outcome.type === 'ok') {
      const day = dayIn(platform.timeZone, platform.now());
      platform.saveFile(
        new Blob([JSON.stringify(outcome.value, null, 2)], { type: 'application/json' }),
        `my-data-${day}.json`,
      );
      setIsDone(true);
    } else {
      setFailure(outcome);
    }
    setBusy(false);
  };
  return (
    <>
      <Button quiet busy={busy} onPress={() => void download()}>
        {texts.download}
      </Button>
      {isDone && <p role="status">{texts.saved}</p>}
      <Failed failure={failure} />
      <Note>{texts.downloadNote}</Note>
    </>
  );
}

function EraseMine({
  name,
  close,
  cancel,
  onSignedOut,
}: {
  name: string;
  close: () => void;
  cancel: ReactNode;
  onSignedOut: () => void;
}) {
  const texts = useMessages().erasingPage;
  return (
    <Shown reading={useRead('/api/v1/me/erasure')}>
      {({ unsettled }) => (
        <EraseForm
          path="/api/v1/me/erase"
          words={texts.mine}
          unsettledTexts={texts.unsettledMine}
          name={name}
          unsettled={unsettled}
          read={(typed_name) => ({ typed_name })}
          onDone={() => {
            close();
            onSignedOut();
          }}
          more={cancel}
        />
      )}
    </Shown>
  );
}
