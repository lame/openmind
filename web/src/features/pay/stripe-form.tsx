import { type ReactNode, useEffect, useRef, useState } from 'react';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { type CardForm, type CardFormAsk, usePlatform } from '../../platform/platform.ts';
import { Alert, Button, Note, Row } from '../../ui/page.tsx';

type Asked = Pick<CardFormAsk, 'publicKey' | 'clientSecret' | 'goal' | 'isTryOut'>;

/** The form in its place, once it is there. `null` if it cannot be shown. */
function useCardForm({ publicKey, clientSecret, goal, isTryOut }: Asked, back: string) {
  const around = useRef<HTMLDivElement>(null);
  const [form, setForm] = useState<CardForm | null | undefined>();
  const language = useLanguage();
  const { cardForm, origin } = usePlatform();
  useEffect(() => {
    // Each form has a place of its own, because the one before it may still be going away.
    const place = document.createElement('div');
    around.current?.append(place);
    let isGone = false;
    let made: CardForm | null = null;
    const asked = { publicKey, clientSecret, goal, isTryOut, language, place };
    void cardForm({ ...asked, back: `${origin}${back}` }).then((form) => {
      made = form;
      if (isGone) {
        form?.close();
      } else {
        setForm(form);
      }
    });
    return () => {
      isGone = true;
      made?.close();
      place.remove();
    };
  }, [cardForm, origin, publicKey, clientSecret, goal, isTryOut, language, back]);
  return { around, form };
}

/** The card is filled in at Stripe, inside our page. */
export function StripeForm({
  back,
  submit,
  onSent,
  more,
  ...asked
}: Asked & {
  /** The address of this page. */
  back: string;
  submit: string;
  /** Also after an error: the connection may have been lost once the money was taken. */
  onSent: (isTaken: boolean) => void;
  /** Another button, next to the main one. */
  more?: ReactNode;
}) {
  const messages = useMessages();
  const texts = messages.payPage;
  const { leave } = usePlatform();
  const { around, form } = useCardForm(asked, back);
  const [state, setState] = useState<{ busy: boolean; wrong?: string }>({ busy: false });
  const send = async (form: CardForm) => {
    setState({ busy: true });
    const wrong = await form.send().catch(() => '');
    setState(
      wrong === null
        ? { busy: false }
        : { busy: false, wrong: wrong === '' ? texts.failed : wrong },
    );
    onSent(wrong === null);
  };
  return (
    <>
      <div ref={around} />
      {form === undefined && <Note>{texts.preparing}</Note>}
      {form === null && <Alert>{texts.noForm}</Alert>}
      {state.wrong !== undefined && <Alert>{state.wrong}</Alert>}
      <Row>
        {form != null && (
          <Button busy={state.busy} onPress={() => void send(form)}>
            {submit}
          </Button>
        )}
        {form === null && (
          <Button
            onPress={() => {
              leave(back);
            }}
          >
            {messages.tryAgain}
          </Button>
        )}
        {more}
      </Row>
    </>
  );
}
