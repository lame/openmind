import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { fullName } from '../../domain/names.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Select } from '../../ui/field.tsx';
import { Item, List, Note, Page } from '../../ui/page.tsx';

export type AccountsShown = Schemas['AccountsShown'];

const MOST = 200;

/** Everyone who signs in, here or on a website of the studio. */
export function AccountsPage({
  show,
  onShow,
}: {
  show: AccountsShown;
  onShow: (show: AccountsShown) => void;
}) {
  const texts = useMessages().accountsPage;
  const reading = useRead('/api/v1/accounts', { show, limit: MOST });
  return (
    <Page title={texts.title}>
      <Note>{texts.why}</Note>
      <Select
        name="show"
        label={texts.show}
        value={show}
        choices={[
          ['recent', texts.shows.recent],
          ['blocked', texts.shows.blocked],
        ]}
        onPick={(picked) => {
          onShow(picked === 'blocked' ? 'blocked' : 'recent');
        }}
      />
      <Shown reading={reading}>
        {({ items, accounts, signed_in, blocked }) => (
          <>
            <p>{texts.counts(accounts, signed_in, blocked)}</p>
            {items.length === 0 && <Note>{texts.nobody}</Note>}
            <List>
              {items.map((line) => (
                <Line key={line.person_id} line={line} />
              ))}
            </List>
            {items.length === MOST && <Note>{texts.first(MOST)}</Note>}
          </>
        )}
      </Shown>
    </Page>
  );
}

function Line({ line }: { line: Schemas['AccountLine'] }) {
  const texts = useMessages().accountsPage;
  const language = useLanguage();
  const { person_id, email, last_seen_at } = line;
  const name = fullName(line);
  const facts = [
    name === '' ? '' : (email ?? ''),
    line.works_here ? texts.worksHere : '',
    line.blocked ? texts.blocked : '',
    line.signed_in ? texts.signedIn : '',
    last_seen_at == null ? texts.never : texts.lastSeen(momentText(last_seen_at, language)),
  ].filter((fact) => fact !== '');
  return (
    <Item>
      <Link to="/clients/$person" params={{ person: person_id }} search={{ part: 'account' }}>
        {name === '' ? (email ?? person_id) : name}
      </Link>
      <Note>{facts.join(' · ')}</Note>
    </Item>
  );
}
