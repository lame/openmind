import { useRead } from '../../api/hooks.ts';
import { momentText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Shown } from '../../parts/shown.tsx';
import { Words } from '../../ui/media.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';

/** What a client answered to emails that send themselves. Nothing at all until there is something. */
export function AnswersOf({ person }: { person: string }) {
  const texts = useMessages().autoEmailsPage;
  const language = useLanguage();
  return (
    <Shown reading={useRead('/api/v1/people/answers', { person_id: person })}>
      {({ items }) =>
        items.length > 0 && (
          <Section title={texts.answersOf}>
            <List>
              {items.map(({ occasion, answer, note, at }) => (
                <Item key={at}>
                  {answer}
                  {note != null && <Words>{note}</Words>}
                  <Note>{`${texts.names[occasion]} · ${momentText(at, language)}`}</Note>
                </Item>
              ))}
            </List>
          </Section>
        )
      }
    </Shown>
  );
}
