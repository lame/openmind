import { useState } from 'react';
import { inLanguage } from '../domain/copy.ts';
import { Tick } from '../ui/field.tsx';
import { Alert, Button, Note, Row, Section, Stack } from '../ui/page.tsx';
import { Coming, Plain } from './plain.tsx';
import type { Entry, View, Visit } from './visit.ts';
import { useSpoken } from './words.ts';

type After = Extract<View, { readonly at: 'after' }>;
type Gift = NonNullable<Entry['gift']>;

/** The goodbye, with what comes next. Whoever left before the end can go back in. */
export function AfterRoom({ visit, view }: { visit: Visit; view: After }) {
  const { language, texts } = useSpoken();
  const { page } = texts;
  const { entry, isStillOn, canGoBack } = view;
  const { event, gift, role } = entry;
  const back = (
    <Row>
      <Button quiet={!isStillOn} onPress={visit.enter}>
        {page.goBack}
      </Button>
    </Row>
  );
  const offer = role === 'guest' && gift != null && isOpen(gift, visit) && (
    <GiftOffer visit={visit} gift={gift} />
  );
  if (isStillOn && event != null) {
    const time = new Intl.DateTimeFormat(language, { timeStyle: 'short' });
    return (
      <Plain title={page.stillOn}>
        <p>{page.stillOnMore(time.format(new Date(event.ends_at)))}</p>
        {back}
        {offer}
      </Plain>
    );
  }
  if (!entry.came) {
    return (
      <Plain title={page.missed}>
        <p>{page.missedMore}</p>
        <Coming />
      </Plain>
    );
  }
  return (
    <Plain title={page.thanks} isNews>
      {offer}
      {offer === false && <Coming />}
      {canGoBack && back}
    </Plain>
  );
}

const isOpen = ({ from, claim }: Gift, visit: Visit): boolean =>
  claim !== 'not_asked' || visit.now() >= Date.parse(from);

/** Something for whoever stayed long enough. Nobody is asked twice. */
function GiftOffer({ visit, gift }: { visit: Visit; gift: Gift }) {
  const { language, texts } = useSpoken();
  const { page } = texts;
  const [claim, setClaim] = useState(gift.claim);
  const title = page.gift(inLanguage(gift.name, language, undefined) ?? '');
  return (
    <Section title={title}>
      {claim === 'not_asked' ? (
        <GiftForm
          visit={visit}
          gift={gift}
          onAsked={() => {
            setClaim('asked');
          }}
        />
      ) : (
        <div role="status">
          <Stack>
            {claim === 'asked' && <strong>{page.giftAsked}</strong>}
            <p>{claim === 'asked' ? page.giftAskedMore : page.giftTold}</p>
          </Stack>
        </div>
      )}
    </Section>
  );
}

function GiftForm({
  visit,
  gift: { stays_for, only_new, needs_news },
  onAsked,
}: {
  visit: Visit;
  gift: Gift;
  onAsked: () => void;
}) {
  const { page } = useSpoken().texts;
  const [state, setState] = useState<'busy' | 'failed' | 'needs-news'>();
  const ask = async (hasTicked: boolean) => {
    if (needs_news && !hasTicked) {
      setState('needs-news');
      return;
    }
    setState('busy');
    const answer = await visit.claim(hasTicked ? page.giftNews : null);
    if (answer === 'asked') {
      onAsked();
    } else {
      setState(answer);
    }
  };
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void ask(new FormData(event.currentTarget).get('news') !== null);
      }}
    >
      <Stack>
        <Note>
          {page.giftRules(stays_for)} {only_new && page.giftNew}
        </Note>
        {needs_news && <Tick name="news" label={page.giftNews} on={false} />}
        {state === 'needs-news' && <Alert>{page.giftNeedsNews}</Alert>}
        {state === 'failed' && <Alert>{page.wrong}</Alert>}
        <Row>
          <Button busy={state === 'busy'}>{page.giftAsk}</Button>
        </Row>
      </Stack>
    </form>
  );
}
