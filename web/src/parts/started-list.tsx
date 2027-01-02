import { Link, type LinkProps } from '@tanstack/react-router';
import type { Started } from '../api/started.ts';
import { useRead } from '../api/hooks.ts';
import { momentText } from '../domain/days.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { usePlatform } from '../platform/platform.ts';
import { Item, List, Note, Section } from '../ui/page.tsx';
import { ActButton } from './act.tsx';
import { goOnWith } from './started.tsx';

/** Where each of them is filled in. */
function placeOf({ procedure, about }: Started): LinkProps {
  const hash = goOnWith({ procedure, about });
  switch (procedure) {
    case 'product':
      return { to: '/settings/products', hash };
    case 'private_session':
      return { to: '/settings/private', hash };
    case 'course':
      return { to: '/courses', search: { studio: about }, hash };
    case 'webinar':
      return { to: '/online', search: { studio: about }, hash };
    case 'flag_test':
      return { to: '/marketing/flags/$flag', params: { flag: about }, hash };
  }
}

/** The long forms that the reader began and did not finish. Nothing when there is none. */
export function StartedList() {
  const texts = useMessages().startPage;
  const language = useLanguage();
  const { timeZone } = usePlatform();
  const { outcome } = useRead('/api/v1/started');
  const items = outcome?.type === 'ok' ? outcome.value.items : [];
  return items.length === 0 ? null : (
    <Section title={texts.started}>
      <List>
        {items.map((one) => {
          const { procedure, about, version } = one;
          const name = texts.begun[procedure];
          return (
            <Item
              key={`${procedure} ${about}`}
              actions={
                <ActButton
                  path="/api/v1/started/drop"
                  input={{ procedure, about, version }}
                  said={`${texts.throwAway}: ${name}`}
                >
                  {texts.throwAway}
                </ActButton>
              }
            >
              <Link {...placeOf(one)}>{name}</Link>
              <Note>{texts.keptAt(momentText(one.kept_at, language, timeZone))}</Note>
            </Item>
          );
        })}
      </List>
    </Section>
  );
}
