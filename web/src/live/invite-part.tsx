import { type SubmitEvent, useId, useRef, useState } from 'react';
import type { PartFacts } from './part.ts';
import type { InRoom } from './room.ts';

type Facts = Pick<InRoom, 'texts'> & { readonly invite: NonNullable<InRoom['invite']> };

/**
 * The one link of a meeting, for its host to pass on. The host's own address opens the room as the
 * host, so the page itself gives them the right one.
 */
export function InvitePart({ room: { invite, texts } }: PartFacts) {
  const [isOpen, setIsOpen] = useState(invite?.startsOpen === true);
  return invite === undefined ? null : (
    <div className="strip">
      {isOpen && (
        <div className="invite">
          <LinkToCopy invite={invite} texts={texts} />
          <ByEmail invite={invite} texts={texts} />
        </div>
      )}
      <button
        type="button"
        aria-expanded={isOpen}
        onClick={() => {
          setIsOpen(!isOpen);
        }}
      >
        {isOpen ? texts.inviteClose : texts.invite}
      </button>
    </div>
  );
}

function LinkToCopy({ invite: { link, copy }, texts }: Facts) {
  const id = useId();
  const field = useRef<HTMLInputElement>(null);
  const [worked, setWorked] = useState<boolean>();
  return (
    <>
      <label htmlFor={id}>{texts.inviteLink}</label>
      <p id={`${id}-hint`}>{texts.inviteHint}</p>
      <div className="row">
        <input
          ref={field}
          id={id}
          readOnly
          value={link}
          aria-describedby={`${id}-hint`}
          onFocus={(event) => {
            event.currentTarget.select();
          }}
        />
        <button
          type="button"
          onClick={() => {
            void copy(link).then((done) => {
              setWorked(done);
              if (!done) {
                field.current?.focus();
              }
            });
          }}
        >
          {texts.inviteCopy}
        </button>
      </div>
      <p role="status" className="said">
        {worked === true && texts.inviteCopied}
        {worked === false && texts.inviteNotCopied}
      </p>
    </>
  );
}

function ByEmail({ invite: { send }, texts }: Facts) {
  const id = useId();
  const [email, setEmail] = useState('');
  const [said, setSaid] = useState('');
  const [isBusy, setIsBusy] = useState(false);
  const submit = async (event: SubmitEvent) => {
    event.preventDefault();
    if (isBusy) {
      return;
    }
    setIsBusy(true);
    setSaid(texts.inviteSending);
    const to = email.trim();
    const state = await send(to);
    const answers = {
      sent: texts.inviteSent(to),
      address: texts.inviteAddress,
      'too-many': texts.inviteTooMany,
      'not-sent': texts.inviteNotSent,
    };
    setSaid(answers[state]);
    if (state === 'sent') {
      setEmail('');
    }
    setIsBusy(false);
  };
  return (
    <form onSubmit={(event) => void submit(event)}>
      <label htmlFor={id}>{texts.inviteEmail}</label>
      <div className="row">
        <input
          id={id}
          type="email"
          required
          maxLength={254}
          // Someone else's address, so the browser does not offer the host's own.
          autoComplete="off"
          value={email}
          onChange={(event) => {
            setEmail(event.currentTarget.value);
          }}
        />
        <button disabled={isBusy}>{texts.inviteSend}</button>
      </div>
      <p role="status" className="said">
        {said}
      </p>
    </form>
  );
}
