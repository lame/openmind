import { useState } from 'react';
import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { momentText } from '../domain/days.ts';
import type { Typed } from '../domain/typed.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { Tick } from '../ui/field.tsx';
import { Item, List, Note, Row, Section } from '../ui/page.tsx';
import { ActButton, ActForm, OpenForm } from './act.tsx';
import { LongTextField, SelectField } from './form.tsx';
import { OwnStudio } from './own-studios.tsx';
import { Shown } from './shown.tsx';

type Content = Schemas['NoteContent'];
type Audience = Content['audience'];

const AUDIENCES = ['all_staff', 'instructors', 'managers'] as const satisfies readonly Audience[];
const EMPTY: Content = { text: '', audience: 'all_staff', sensitive: false, pinned: false };

/** What staff wrote down about a client, on the client's own page. */
export function NotesOf({ person }: { person: string }) {
  const texts = useMessages().notesPage;
  const [studio, setStudio] = useState<string>();
  return (
    <Section title={texts.title}>
      <OwnStudio chosen={studio} onPick={setStudio}>
        {({ studio_id }) => <NotesAt key={studio_id} studio={studio_id} person={person} />}
      </OwnStudio>
    </Section>
  );
}

/** The same, for whoever works in this studio. */
export function NotesAt({ studio, person }: { studio: string; person: string }) {
  const texts = useMessages().notesPage;
  const about = { studio_id: studio, person_id: person };
  return (
    <Shown
      reading={useRead('/api/v1/people/notes', about)}
      missing={<Note>{texts.elsewhere}</Note>}
    >
      {({ items, some_hidden }) => (
        <>
          {items.length === 0 ? (
            !some_hidden && <p>{texts.none}</p>
          ) : (
            <List>
              {items.map((note) => (
                <OneNote key={note.note_id} studio={studio} note={note} />
              ))}
            </List>
          )}
          {some_hidden && <Note>{texts.hidden}</Note>}
          <Row>
            <OpenForm label={texts.write}>
              {(close, cancel) => (
                <ActForm
                  path="/api/v1/people/notes/write"
                  read={(typed) => ({ ...about, content: contentOf(typed) })}
                  marks={MARKS}
                  onDone={close}
                  more={cancel}
                >
                  <NoteFields now={EMPTY} />
                </ActForm>
              )}
            </OpenForm>
          </Row>
        </>
      )}
    </Shown>
  );
}

const MARKS = { 'content.text': ['text'] };

const contentOf = (typed: Typed): Content => ({
  text: typed.text('text'),
  audience: AUDIENCES.find((one) => one === typed.text('audience')) ?? 'managers',
  sensitive: typed.isOn('sensitive'),
  pinned: typed.isOn('pinned'),
});

function NoteFields({ now }: { now: Content }) {
  const texts = useMessages().notesPage;
  return (
    <>
      <LongTextField name="text" label={texts.text} hint={texts.textHint} value={now.text} />
      <SelectField
        name="audience"
        label={texts.audience}
        value={now.audience}
        choices={AUDIENCES.map((one) => [one, texts.audiences[one]])}
      />
      <Tick name="sensitive" label={texts.sensitive} on={now.sensitive} />
      <Note>{texts.sensitiveHint}</Note>
      <Tick name="pinned" label={texts.pin} on={now.pinned} />
    </>
  );
}

/** Enough of it to know which one is meant. */
const LONGEST_START = 40;

function OneNote({ studio, note }: { studio: string; note: Schemas['NoteInfo'] }) {
  const texts = useMessages().notesPage;
  const language = useLanguage();
  const { note_id, content, author, written_at, can_change, version } = note;
  const input = { studio_id: studio, note_id };
  const start = content.text.replaceAll('\n', ' ').slice(0, LONGEST_START);
  const facts = [
    content.pinned && texts.isPinned,
    content.sensitive && texts.isSensitive,
    texts.audiences[content.audience],
    author,
    momentText(written_at, language),
  ];
  return (
    <Item
      actions={
        can_change && (
          <>
            <OpenForm label={texts.change} said={texts.changeOf(start)}>
              {(close, cancel) => (
                <ActForm
                  path="/api/v1/people/notes/change"
                  version={version}
                  read={(typed, opened) => ({
                    ...input,
                    version: opened,
                    content: contentOf(typed),
                  })}
                  marks={MARKS}
                  onDone={close}
                  more={cancel}
                >
                  <NoteFields now={content} />
                </ActForm>
              )}
            </OpenForm>
            <ActButton
              path="/api/v1/people/notes/remove"
              input={input}
              said={texts.removeOf(start)}
            >
              {texts.remove}
            </ActButton>
          </>
        )
      }
    >
      <Lines text={content.text} />
      <Note>{facts.filter(Boolean).join(' · ')}</Note>
    </Item>
  );
}

/** A text as it was written, line by line. */
function Lines({ text }: { text: string }) {
  return text.split('\n').map((line, place) => <p key={place}>{line}</p>);
}
