import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Page } from '../../ui/page.tsx';

type Line = Schemas['ChangeSetLine'];

/** Who proposed it, and where it stands. */
export function Origin({ line }: { line: Line }) {
  const texts = useMessages().proposalsPage;
  const language = useLanguage();
  const { program, person_name, state, expires_at } = line;
  const by = program == null ? texts.by(person_name) : texts.byProgram(program, person_name);
  const until = state === 'open' ? ` ${texts.until(momentText(expires_at, language))}` : '';
  return (
    <Note>
      {texts.states[state]}
      {until} · {by}
    </Note>
  );
}

export function ProposalsPage() {
  const texts = useMessages().proposalsPage;
  return (
    <Page title={texts.title}>
      <Shown reading={useRead('/api/v1/change-sets')}>
        {({ items }) =>
          items.length === 0 ? (
            <Note>{texts.none}</Note>
          ) : (
            <List>
              {items.map((line) => (
                <Item key={line.change_set_id}>
                  <Link to="/proposals/$set" params={{ set: line.change_set_id }}>
                    {line.title}
                  </Link>
                  <Origin line={line} />
                </Item>
              ))}
            </List>
          )
        }
      </Shown>
    </Page>
  );
}
