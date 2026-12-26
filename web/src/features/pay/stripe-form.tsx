import { type ReactNode, useEffect, useRef, useState } from 'react';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { type CardForm, type CardFormAsk, usePlatform } from '../../platform/platform.ts';
import { Alert, Button, Note, Row } from '../../ui/page.tsx';

type Asked = Pick<CardFormAsk, 'publicKey' | 'clientSecret' | 'goal'>;

/** The form in its place, once it is there. `null` if it cannot be shown. */
function useCardForm({ publicKey, clientSecret, goal }: Asked, back: string) {
  const place = useRef<HTMLDivElement>(null);
  const [form, setForm] = useState<CardForm | null | undefined>();
  const language = useLanguage();
  const { cardForm, origin } = usePlatform();
  useEffect(() => {
    if (place.current === null) {
      return;
    }
    let isGone = false;
    let made: CardForm | null = null;
    const asked = {
      publicKey,
      clientSecret,
      goal,
      language,
      place: place.current,
    };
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
    };
  }, [cardForm, origin, publicKey, clientSecret, goal, language, back]);
  return { place, form };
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
  onSent: () => void;
  /** Another button, next to the main one. */
  more?: ReactNode;
}) {
  const texts = useMessages().payPage;
  const { place, form } = useCardForm(asked, back);
  const [state, setState] = useState<{ busy: boolean; wrong?: string }>({
    busy: false,
  });
  const send = async (form: CardForm) => {
    setState({ busy: true });
    const wrong = await form.send();
    if (wrong === null) {
      onSent();
    } else {
      setState({ busy: false, wrong: wrong === '' ? texts.notTaken : wrong });
    }
  };
  return (
    <>
      <div ref={place} />
      {form === undefined && <Note>{texts.preparing}</Note>}
      {form === null && <Alert>{texts.noForm}</Alert>}
      {state.wrong !== undefined && <Alert>{state.wrong}</Alert>}
      <Row>
        {form != null && (
          <Button busy={state.busy} onPress={() => void send(form)}>
            {submit}
          </Button>
        )}
        {more}
      </Row>
    </>
  );
}
