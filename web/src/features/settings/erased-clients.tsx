import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { dateText, onClock } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Item, List, Note, Section } from '../../ui/page.tsx';

/** The clients who were deleted, and the services that still have to forget them. */
export function ErasedClients() {
  const texts = useMessages().erasingPage;
  return (
    <Section title={texts.deleted}>
      <Shown reading={useRead('/api/v1/erasures')}>
        {({ items }) =>
          items.length === 0 ? (
            <Note>{texts.none}</Note>
          ) : (
            <List>
              {items.map((one) => (
                <OneErased key={one.person_id} info={one} />
              ))}
            </List>
          )
        }
      </Shown>
    </Section>
  );
}

function OneErased({ info }: { info: Schemas['ErasureInfo'] }) {
  const messages = useMessages();
  const texts = messages.erasingPage;
  const language = useLanguage();
  const { timeZone } = usePlatform();
  const names: Readonly<Record<string, string>> = texts.services;
  const { erased_at, open_at, is_kept } = info;
  const stillAt = open_at.map((service) => names[service] ?? service).join(', ');
  return (
    <Item>
      {dateText(onClock(timeZone, erased_at).day, language)}
      {open_at.length > 0 && (
        <>
          <Note>{texts.stillAt(stillAt)}</Note>
          <Note>{texts.triesAgain}</Note>
        </>
      )}
      {!is_kept && <Note>{texts.notKept}</Note>}
    </Item>
  );
}
