import { type ReactNode, useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Words } from '../../ui/media.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { PlanField } from './plan-field.tsx';
import { WritePost } from './write-form.tsx';

type Idea = Schemas['IdeaInfo'];

/** Ideas, noted down before they are posts. */
export function IdeasTab() {
  const texts = useMessages().marketingPage;
  return (
    <Section title={texts.ideas}>
      <OpenForm label={texts.addIdea}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/marketing/ideas/create"
            read={readIdea}
            onDone={close}
            more={cancel}
          >
            <IdeaFields />
          </ActForm>
        )}
      </OpenForm>
      <Shown reading={useRead('/api/v1/marketing/ideas')}>
        {({ items }) => (
          <>
            {items.length === 0 && <p>{texts.noIdeas}</p>}
            <List>
              {items.map((idea) => (
                <OneIdea key={idea.idea_id} idea={idea} />
              ))}
            </List>
          </>
        )}
      </Shown>
    </Section>
  );
}

function OneIdea({ idea }: { idea: Idea }) {
  const messages = useMessages();
  const texts = messages.marketingPage;
  const { idea_id, title, note, posts } = idea;
  const change = texts.change;
  return (
    <Item
      actions={
        <>
          <WritePost label={texts.write} idea={idea} />
          <OpenForm label={change} said={`${change}: ${title}`} title={title}>
            {(close, cancel) => <ChangeIdea idea={idea} close={close} cancel={cancel} />}
          </OpenForm>
          <OpenForm label={messages.remove} said={`${messages.remove}: ${title}`} title={title}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/marketing/ideas/archive"
                submit={messages.remove}
                read={() => ({ idea_id })}
                onDone={close}
                more={cancel}
              >
                <p>{texts.removesIdea}</p>
              </ActForm>
            )}
          </OpenForm>
        </>
      }
    >
      <strong>{title}</strong>
      {note !== '' && <Words>{note}</Words>}
      {posts > 0 && <Note>{texts.postsMade(posts)}</Note>}
    </Item>
  );
}

const readIdea = (typed: Typed): Schemas['CreateIdea'] => ({
  title: typed.text('title'),
  note: typed.text('note'),
  plan_id: typed.maybe('plan_id'),
});

function ChangeIdea({
  idea: given,
  close,
  cancel,
}: {
  idea: Idea;
  close: () => void;
  cancel: ReactNode;
}) {
  // What a colleague saves meanwhile must not pass for something this person saw.
  const [idea] = useState(given);
  const { idea_id, version } = idea;
  return (
    <ActForm
      path="/api/v1/marketing/ideas/change"
      read={(typed) => ({ ...readIdea(typed), idea_id, version })}
      onDone={close}
      more={cancel}
    >
      <IdeaFields idea={idea} />
    </ActForm>
  );
}

function IdeaFields({ idea }: { idea?: Idea }) {
  const texts = useMessages().marketingPage;
  return (
    <>
      <TextField name="title" label={texts.ideaTitle} value={idea?.title} />
      <LongTextField name="note" label={texts.ideaNote} value={idea?.note ?? ''} />
      <PlanField chosen={idea?.plan_id ?? null} />
    </>
  );
}
