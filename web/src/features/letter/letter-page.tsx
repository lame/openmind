import { useState } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useAct, useRead } from '../../api/hooks.ts';
import { inLanguage } from '../../domain/copy.ts';
import { dayText } from '../../domain/days.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm } from '../../parts/act.tsx';
import { useOwnLanguage } from '../../parts/company.ts';
import { ChoicesField, Failed, LongTextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Button, Note, Page, Row, Section } from '../../ui/page.tsx';

type Letter = Schemas['LetterPage'];

/** Those that always ask or offer something, so there was more here before. */
const ENDS: readonly Letter['occasion'][] = ['first_visit', 'stayed_away', 'free_class'];

/**
 * Where the link in an email that sent itself leads. Programs that check emails open every link in
 * them, so nothing happens here until someone presses.
 */
export function LetterPage({ token }: { token: string }) {
  const texts = useMessages().letterPage;
  const reading = useRead('/api/v1/letters/look', { token });
  const { outcome } = reading;
  const title = outcome?.type === 'ok' ? outcome.value.studio_name : '';
  const isWrong =
    outcome?.type === 'problem' && outcome.problem.code === 'not_found' && texts.wrongLink;
  return (
    <Page title={title || texts.title}>
      {isWrong ? (
        <p role="alert">{isWrong}</p>
      ) : (
        <Shown reading={reading}>{(letter) => <Parts letter={letter} token={token} />}</Shown>
      )}
    </Page>
  );
}

function Parts({ letter, token }: { letter: Letter; token: string }) {
  const texts = useMessages().letterPage;
  const { offer, answers, languages } = letter;
  const isBare = offer == null && answers.length === 0;
  const wasMore = ENDS.includes(letter.occasion) || languages.length <= 1;
  return (
    <>
      {offer != null && <Offer offer={offer} token={token} />}
      {answers.length > 0 && <Answer letter={letter} token={token} />}
      {isBare && wasMore && <p>{texts.over}</p>}
      {languages.length > 1 && <Languages letter={letter} token={token} />}
    </>
  );
}

function Offer({
  offer: { gives, is_taken },
  token,
}: {
  offer: Schemas['LetterOffer'];
  token: string;
}) {
  const texts = useMessages().letterPage;
  const taking = useAct('/api/v1/letters/take');
  const says = useOfferTexts(gives);
  return (
    <Section title={says.title}>
      <div role="status">{is_taken && <p>{says.taken}</p>}</div>
      {is_taken ? (
        <a href="/">{texts.seeClasses}</a>
      ) : (
        <>
          <p>{says.mean}</p>
          <Button busy={taking.busy} onPress={() => void taking.act({ token })}>
            {says.take}
          </Button>
        </>
      )}
      <Failed failure={taking.failure} />
    </Section>
  );
}

function useOfferTexts(gives: Schemas['LetterGives']) {
  const { freeClass, moreDays } = useMessages().letterPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  if (gives.type === 'free_class') {
    const name = inLanguage(gives.name, language, own) ?? '';
    return { ...freeClass, mean: freeClass.mean(name, dayText(gives.until, language)) };
  }
  const day = dayText(gives.ends_on, language);
  return {
    title: moreDays.title,
    mean: moreDays.mean(day, gives.days),
    take: moreDays.take(gives.days),
    taken: moreDays.taken(day),
  };
}

function Answer({ letter, token }: { letter: Letter; token: string }) {
  const texts = useMessages().letterPage;
  const [isAgain, setIsAgain] = useState(false);
  const { occasion, answers, answers_in, is_answered } = letter;
  const question = occasion === 'stayed_away' ? texts.whyAway : texts.whatHope;
  const isDone = is_answered && !isAgain;
  return (
    <Section title={isDone ? texts.thanks : question}>
      <div role="status">{isDone && <p>{texts.answered}</p>}</div>
      {isDone ? (
        <Row>
          <Button
            quiet
            onPress={() => {
              setIsAgain(true);
            }}
          >
            {texts.answerAgain}
          </Button>
        </Row>
      ) : (
        <ActForm
          path="/api/v1/letters/answer"
          submit={texts.send}
          needs={() => ['answer']}
          read={(typed) => ({ token, answer: typed.text('answer'), note: typed.text('note') })}
          onDone={() => {
            setIsAgain(false);
          }}
        >
          <Note>{texts.noNeed}</Note>
          <ChoicesField
            name="answer"
            kind="one"
            lang={answers_in}
            label={texts.choose}
            chosen={[]}
            choices={answers.map((answer) => [answer, answer] as const)}
          />
          <LongTextField name="note" label={texts.note} hint={texts.noteHint} />
        </ActForm>
      )}
    </Section>
  );
}

function Languages({ letter: { language, languages }, token }: { letter: Letter; token: string }) {
  const texts = useMessages().letterPage;
  const changing = useAct('/api/v1/letters/language');
  return (
    <Section title={texts.languageTitle}>
      <p role="status">{texts.languageNow(ownName(language))}</p>
      <Row>
        {languages
          .filter((other) => other !== language)
          .map((other) => (
            <span key={other} lang={other}>
              <Button
                quiet
                busy={changing.busy}
                onPress={() => void changing.act({ token, language: other })}
              >
                {ownName(other)}
              </Button>
            </span>
          ))}
      </Row>
      <Failed failure={changing.failure} />
    </Section>
  );
}

/** A language as its own speakers call it, for whoever reads no other. */
function ownName(language: string): string {
  const name =
    new Intl.DisplayNames([language], { type: 'language' }).of(
      new Intl.Locale(language).language,
    ) ?? language;
  return name.charAt(0).toLocaleUpperCase(language) + name.slice(1);
}
