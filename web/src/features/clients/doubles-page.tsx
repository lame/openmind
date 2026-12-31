import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { fullName } from '../../domain/names.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, OpenForm } from '../../parts/act.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Page } from '../../ui/page.tsx';
import { Compare, type OnJoined } from './joining.tsx';

/** Pairs of records that may be of one person, so someone looks at each. */
export function DoublesPage({ onJoined }: { onJoined: OnJoined }) {
  const texts = useMessages().joiningPage;
  return (
    <Page title={texts.doubles}>
      <Note>{texts.doublesWhy}</Note>
      <Shown reading={useRead('/api/v1/people/doubles')}>
        {({ items }) =>
          items.length === 0 ? (
            <p>{texts.noDoubles}</p>
          ) : (
            <List>
              {items.map((pair) => (
                <Pair
                  key={`${pair.one.person_id} ${pair.two.person_id}`}
                  pair={pair}
                  onJoined={onJoined}
                />
              ))}
            </List>
          )
        }
      </Shown>
    </Page>
  );
}

function Pair({ pair, onJoined }: { pair: Schemas['Double']; onJoined: OnJoined }) {
  const texts = useMessages().joiningPage;
  const { one, two, alike } = pair;
  const [first, second] = [fullName(one), fullName(two)];
  return (
    <Item
      actions={
        <>
          <OpenForm
            label={texts.compare}
            said={texts.compareSaid(first, second)}
            title={texts.title}
          >
            {(close, cancel) => (
              <Compare
                one={one.person_id}
                two={two.person_id}
                cancel={cancel}
                onJoined={(kept) => {
                  close();
                  onJoined(kept);
                }}
              />
            )}
          </OpenForm>
          <ActButton
            path="/api/v1/people/doubles/apart"
            input={{ one_id: one.person_id, two_id: two.person_id }}
            said={texts.apartSaid(first, second)}
          >
            {texts.apart}
          </ActButton>
        </>
      }
    >
      <Person line={one} />
      <Person line={two} />
      <Note>{texts.alike[alike]}</Note>
    </Item>
  );
}

function Person({ line }: { line: Schemas['PersonLine'] }) {
  return (
    <p>
      <Link to="/clients/$person" params={{ person: line.person_id }}>
        {fullName(line)}
      </Link>{' '}
      {line.email ?? line.phone}
    </p>
  );
}
