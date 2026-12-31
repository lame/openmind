import { type ReactNode, useState } from 'react';
import type { ActInput, Schemas } from '../../api/client.ts';
import type { Typed } from '../../domain/typed.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { useLanguageNames } from '../../parts/copy-fields.tsx';
import { SelectField } from '../../parts/form.tsx';
import { Alert, Button, Row } from '../../ui/page.tsx';
import { PictureLacks, usePictureLacks } from './email-pictures.tsx';

type TestPath = '/api/v1/marketing/campaigns/test' | '/api/v1/marketing/auto-emails/test';

const languageIn = (typed: Typed, languages: readonly string[]): string =>
  languages.length > 1 ? typed.text('language') : (languages[0] ?? '');

/** Sends a copy of an email to whoever asks for it, and to nobody else. */
export function TestEmail<Path extends TestPath>({
  path,
  input,
  languages,
  pictures,
  otherLacks = [],
  close,
  cancel,
}: {
  path: Path;
  /** What is sent besides the language. */
  input: (language: string) => ActInput<Path>;
  /** Those the email is written in. */
  languages: readonly string[];
  /** The pictures that it shows. */
  pictures: readonly string[];
  /** What else keeps it from going out. */
  otherLacks?: readonly string[];
  close: () => void;
  cancel: ReactNode;
}) {
  const messages = useMessages();
  const texts = messages.emailsPage;
  const nameOf = useLanguageNames();
  const lacks = usePictureLacks(pictures);
  const [sent, setSent] = useState<Schemas['TestOnItsWay']>();
  if (lacks.length > 0 || otherLacks.length > 0) {
    return (
      <>
        {otherLacks.map((said) => (
          <Alert key={said}>{said}</Alert>
        ))}
        <PictureLacks lacks={lacks} />
        <Row>{cancel}</Row>
      </>
    );
  }
  if (sent !== undefined) {
    return (
      <>
        <p role="status">{texts.onItsWay(sent.address)}</p>
        {sent.comes_back && <Alert>{texts.testComesBack}</Alert>}
        <Row>
          <Button quiet onPress={close}>
            {messages.close}
          </Button>
          <Button
            quiet
            onPress={() => {
              setSent(undefined);
            }}
          >
            {texts.sendAnother}
          </Button>
        </Row>
      </>
    );
  }
  return (
    <ActForm
      path={path}
      submit={texts.test}
      read={(typed) => input(languageIn(typed, languages))}
      onDone={(answer) => {
        setSent(answer);
      }}
      more={cancel}
    >
      <p>{texts.testMeans}</p>
      {languages.length > 1 && (
        <SelectField
          name="language"
          label={texts.language}
          value={languages[0]}
          choices={languages.map((tag) => [tag, nameOf(tag)] as const)}
        />
      )}
    </ActForm>
  );
}
