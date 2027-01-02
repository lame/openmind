import { Link } from '@tanstack/react-router';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActButton, ActForm, OpenForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { can, canFor, useMe } from '../../parts/me.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Page, Section } from '../../ui/page.tsx';
import { ErasedClients } from './erased-clients.tsx';

type Tag = Schemas['TagInfo'];
type Level = Schemas['ClientLevelInfo'];

const NEW_TAG = '#5a626c';

/** Tags and levels: what all clients are sorted by. */
export function TagsPage() {
  const { clientsPage: texts, settingsPage } = useMessages();
  const me = useMe();
  return (
    <Page
      title={settingsPage.clients}
      back={
        <Link to="/clients" activeOptions={{ exact: true }}>
          {texts.title}
        </Link>
      }
    >
      <Section title={texts.tags}>
        <Shown reading={useRead('/api/v1/tags')}>{({ items }) => <Tags tags={items} />}</Shown>
      </Section>
      {can(me, 'company.edit') && <LevelSettings />}
      {canFor(me, 'company.edit', null) && <ErasedClients />}
    </Page>
  );
}

function LevelSettings() {
  const texts = useMessages().clientsPage;
  return (
    <Section title={texts.levels}>
      <Note>{texts.levelsWhy}</Note>
      <Shown reading={useRead('/api/v1/client-levels')}>
        {({ items }) => <Levels levels={items} />}
      </Shown>
    </Section>
  );
}

const readTag = (typed: Typed) => ({ name: typed.text('name'), color: typed.text('color') });

function TagFields({ now }: { now?: Tag }) {
  const messages = useMessages();
  return (
    <>
      <TextField name="name" required label={messages.settingsPage.name} value={now?.name} />
      <TextField
        name="color"
        type="color"
        label={messages.clientsPage.color}
        value={now?.color ?? NEW_TAG}
      />
    </>
  );
}

function Tags({ tags }: { tags: readonly Tag[] }) {
  const messages = useMessages();
  const texts = messages.clientsPage;
  return (
    <>
      <List>
        {tags.map((tag) => (
          <Item
            key={tag.tag_id}
            actions={
              <>
                <OpenForm label={messages.settingsPage.change} title={tag.name}>
                  {(close, cancel) => (
                    <ActForm
                      path="/api/v1/tags/change"
                      read={(typed) => ({ tag_id: tag.tag_id, ...readTag(typed) })}
                      onDone={close}
                      more={cancel}
                    >
                      <TagFields now={tag} />
                    </ActForm>
                  )}
                </OpenForm>
                <ActButton path="/api/v1/tags/archive" input={{ tag_id: tag.tag_id }}>
                  {messages.remove}
                </ActButton>
              </>
            }
          >
            {tag.name}
          </Item>
        ))}
      </List>
      <OpenForm label={texts.makeTag}>
        {(close, cancel) => (
          <ActForm path="/api/v1/tags/create" read={readTag} onDone={close} more={cancel}>
            <TagFields />
          </ActForm>
        )}
      </OpenForm>
    </>
  );
}

/** The ids with one of them a place higher. */
function raised(levels: readonly Level[], at: number): string[] {
  const ids = levels.map(({ client_level_id }) => client_level_id);
  const [one] = ids.splice(at, 1);
  return one === undefined ? ids : ids.toSpliced(at + 1, 0, one);
}

/** The highest first, as people think of them. The server has the lowest first. */
function Levels({ levels }: { levels: readonly Level[] }) {
  const messages = useMessages();
  const settings = messages.settingsPage;
  const texts = messages.clientsPage;
  return (
    <>
      <List>
        {levels
          .map(({ client_level_id, name }, at) => (
            <Item
              key={client_level_id}
              actions={
                <>
                  {at < levels.length - 1 && (
                    <ActButton
                      path="/api/v1/client-levels/order"
                      input={{ client_level_ids: raised(levels, at) }}
                    >
                      {texts.higher}
                    </ActButton>
                  )}
                  <OpenForm label={settings.change} title={name}>
                    {(close, cancel) => (
                      <ActForm
                        path="/api/v1/client-levels/rename"
                        read={(typed) => ({ client_level_id, name: typed.text('name') })}
                        onDone={close}
                        more={cancel}
                      >
                        <TextField name="name" required label={settings.name} value={name} />
                      </ActForm>
                    )}
                  </OpenForm>
                  <ActButton path="/api/v1/client-levels/archive" input={{ client_level_id }}>
                    {messages.remove}
                  </ActButton>
                </>
              }
            >
              {name}
            </Item>
          ))
          .toReversed()}
      </List>
      <OpenForm label={texts.makeLevel}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/client-levels/create"
            read={(typed) => ({ name: typed.text('name') })}
            onDone={close}
            more={cancel}
          >
            <TextField name="name" required label={settings.name} />
          </ActForm>
        )}
      </OpenForm>
    </>
  );
}
