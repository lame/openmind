import { useState } from 'react';
import type { Schemas } from '../api/client.ts';
import { fullName } from '../domain/names.ts';
import { useMessages } from '../i18n/context.ts';
import { List, Row, Stack } from '../ui/page.tsx';
import { ActButton, OpenForm } from './act.tsx';
import { BookAtDesk } from './book-at-desk.tsx';
import { type AtDesk, FindAtDesk, FoundLine, FoundOne } from './find-at-desk.tsx';
import type { Studio } from './own-studios.tsx';

type Session = Schemas['OfficeSession'];
type Line = Schemas['RosterLine'];

/** Checks in whoever came, or takes it back. */
export function CheckIn({ studio, line, isOpen }: { studio: Studio; line: Line; isOpen: boolean }) {
  const texts = useMessages().deskPage;
  const input = { studio_id: studio.studio_id, booking_id: line.booking_id };
  const name = fullName(line);
  return (
    <>
      {line.state === 'booked' && isOpen && (
        <ActButton path="/api/v1/desk/check-in" input={input} said={`${texts.checkIn}: ${name}`}>
          {texts.checkIn}
        </ActButton>
      )}
      {line.state === 'attended' && (
        <ActButton path="/api/v1/desk/undo-check-in" input={input} said={`${texts.undo}: ${name}`}>
          {texts.undo}
        </ActButton>
      )}
    </>
  );
}

/** Finds someone, and books them with one press. */
export function BookSomeone({ studio, session }: { studio: Studio; session: Session }) {
  const texts = useMessages().deskPage;
  const { studio_id } = studio;
  const [added, setAdded] = useState<string>();
  return (
    <OpenForm label={texts.book}>
      {(close, cancel) => {
        const deeds = (found: AtDesk) => (
          <BookAtDesk studio={studio_id} session={session} person={found.person} onDone={close} />
        );
        return (
          <Stack>
            <FindAtDesk
              studio={studio_id}
              label={texts.findPerson}
              isFirst
              deeds={deeds}
              onAdded={setAdded}
            >
              {added !== undefined && (
                <FoundOne studio={studio_id} person={added}>
                  {(found) => (
                    <List>
                      <FoundLine found={found}>{deeds(found)}</FoundLine>
                    </List>
                  )}
                </FoundOne>
              )}
            </FindAtDesk>
            <Row>{cancel}</Row>
          </Stack>
        );
      }}
    </OpenForm>
  );
}
