import type { Schemas } from '../api/client.ts';
import { useRead } from '../api/hooks.ts';
import { inLanguage } from '../domain/copy.ts';
import { momentText } from '../domain/days.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { Facts, Note, Onward, Prose, Row, Stack } from '../ui/page.tsx';
import { OpenForm } from './act.tsx';
import { useOwnLanguage } from './company.ts';
import style from './filled-form.module.css';
import { Shown } from './shown.tsx';

type FilledForm = Schemas['FilledForm'];
type Question = Schemas['Question'];

interface Words {
  readonly language: string;
  readonly own: string | undefined;
  readonly yes: string;
  readonly no: string;
  readonly hidden: string;
  readonly onPaper: string;
  readonly noAnswer: string;
}

/** A button that opens a form as it was signed. Staff open it at a studio, clients their own. */
export function OpenFilled({
  title,
  answer,
  studio,
}: {
  title: string;
  /** The id of the signed form. */
  answer: string;
  studio?: string;
}) {
  const texts = useMessages().filledPage;
  return (
    <OpenForm label={texts.open} said={`${texts.open}: ${title}`} title={title} isShow>
      {(_, cancel) => (
        <Stack>
          {studio === undefined ? (
            <MyOne answer={answer} />
          ) : (
            <StudioOne studio={studio} answer={answer} />
          )}
          <Row>{cancel}</Row>
        </Stack>
      )}
    </OpenForm>
  );
}

function MyOne({ answer }: { answer: string }) {
  return (
    <Shown reading={useRead('/api/v1/me/forms/one', { form_answer_id: answer })}>
      {(form) => <Filled form={form} />}
    </Shown>
  );
}

function StudioOne({ studio, answer }: { studio: string; answer: string }) {
  return (
    <Shown
      reading={useRead('/api/v1/people/forms/one', {
        studio_id: studio,
        form_answer_id: answer,
      })}
    >
      {(form) => <Filled form={form} />}
    </Shown>
  );
}

const optionWords = (
  question: Question,
  option: number,
  language: string,
  own: string | undefined,
): string => {
  if (question.kind.type !== 'one_of') {
    return '';
  }
  const pick = question.kind.options[option];
  return pick === undefined ? '' : (inLanguage(pick, language, own) ?? '');
};

function answerWords(question: Question, form: FilledForm, words: Words): string {
  if (form.hidden.includes(question.key)) {
    return words.hidden;
  }
  const answer = form.answers?.[question.key];
  if (answer === undefined) {
    return form.on_paper ? words.onPaper : words.noAnswer;
  }
  if (answer.type === 'text') {
    return answer.text;
  }
  if (answer.type === 'yes_no') {
    return answer.yes ? words.yes : words.no;
  }
  return optionWords(question, answer.option, words.language, words.own);
}

const factsOf = (
  form: FilledForm,
  words: Words,
  texts: ReturnType<typeof useMessages>['filledPage'],
) => {
  const questionFacts = form.content.questions.map((question): readonly [string, string] => [
    inLanguage(question.ask, words.language, words.own) ?? '',
    answerWords(question, form, words),
  ]);
  const signedName = form.signed_name;
  return [
    questionFacts,
    [
      ...(signedName != null && signedName !== '' ? [[texts.signedName, signedName] as const] : []),
      [texts.signedAt, momentText(form.signed_at, words.language)] as const,
    ],
  ] as const;
};

function Filled({ form }: { form: FilledForm }) {
  const messages = useMessages();
  const texts = messages.filledPage;
  const language = useLanguage();
  const own = useOwnLanguage();
  const copy = inLanguage(form.content.copy, language, own);
  const words: Words = {
    language,
    own,
    yes: messages.bookingPage.yes,
    no: messages.bookingPage.no,
    hidden: texts.hidden,
    onPaper: texts.onPaper,
    noAnswer: texts.noAnswer,
  };
  const [questions, signature] = factsOf(form, words, texts);
  return (
    <>
      {copy !== undefined && copy.text !== '' && <Prose>{copy.text}</Prose>}
      {questions.length > 0 && <Facts facts={questions} />}
      <Facts facts={signature} />
      {form.by_guardian && <Note>{texts.byGuardian}</Note>}
      {form.on_paper && <Note>{texts.paper}</Note>}
      {form.pages_hidden && <Note>{texts.pagesHidden}</Note>}
      <FilledPages pages={form.pages} />
    </>
  );
}

function FilledPages({ pages }: { pages: readonly Schemas['FormPage'][] }) {
  const texts = useMessages().filledPage;
  const all = pages.length;
  return (
    <>
      {pages.map((page, at) =>
        page.is_pdf ? (
          <Onward key={at}>
            <a href={page.address} target="_blank" rel="noreferrer">
              {texts.pdf(at + 1, all)}
            </a>
          </Onward>
        ) : (
          // The dialog is narrow for small writing. Alone in a tab it can be as large as it is.
          <a key={at} href={page.address} target="_blank" rel="noreferrer">
            <img
              loading="lazy"
              src={page.address}
              alt={texts.page(at + 1, all)}
              className={style['page']}
            />
          </a>
        ),
      )}
    </>
  );
}
