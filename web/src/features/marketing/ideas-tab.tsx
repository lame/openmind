import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { LongTextField, TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Words } from '../../ui/media.tsx';
import { Note, Section } from '../../ui/page.tsx';
import { useChannels } from './facts.ts';
import { PlanField } from './plan-field.tsx';
import { type RowForm, Rows } from './rows.tsx';
import { WriteForm } from './write-form.tsx';

type Idea = Schemas['IdeaInfo'];

/** Ideas, noted down before they are posts. */
export function IdeasTab() {
  const texts = useMessages().marketingPage;
  const forms = useForms();
  // Read now, so that the form for a post opens at once.
  useChannels();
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
          <Rows
            rows={items}
            idOf={({ idea_id }) => idea_id}
            nameOf={({ title }) => title}
            empty={texts.noIdeas}
            forms={() => forms}
          >
            {({ title, note, posts }) => (
              <>
                <strong>{title}</strong>
                {note !== '' && <Words>{note}</Words>}
                {posts > 0 && <Note>{texts.postsMade(posts)}</Note>}
              </>
            )}
          </Rows>
        )}
      </Shown>
    </Section>
  );
}

function useForms(): readonly RowForm<Idea>[] {
  const messages = useMessages();
  const texts = messages.marketingPage;
  return [
    {
      label: texts.write,
      show: (idea, close, cancel) => <WriteForm idea={idea} cancel={cancel} onDone={close} />,
    },
    {
      label: texts.change,
      show: (idea, close, cancel) => <ChangeIdea idea={idea} close={close} cancel={cancel} />,
    },
    {
      label: messages.remove,
      show: ({ idea_id }, close, cancel) => (
        <ActForm
          path="/api/v1/marketing/ideas/archive"
          submit={messages.remove}
          read={() => ({ idea_id })}
          onDone={close}
          more={cancel}
        >
          <p>{texts.removesIdea}</p>
        </ActForm>
      ),
    },
  ];
}

const readIdea = (typed: Typed): Schemas['CreateIdea'] => ({
  title: typed.text('title'),
  note: typed.text('note'),
  plan_id: typed.maybe('plan_id'),
});

function ChangeIdea({ idea, close, cancel }: { idea: Idea; close: () => void; cancel: ReactNode }) {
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
