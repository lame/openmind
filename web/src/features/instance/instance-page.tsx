import { useQuery } from '@tanstack/react-query';
import type { Instance, Outcome } from '../../api/client.ts';
import { useApi } from '../../api/context.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { Button, Facts, Page } from '../../ui/page.tsx';

/** Who this instance belongs to, and what it speaks. */
export function InstancePage() {
  const api = useApi();
  const messages = useMessages();
  const { data, refetch } = useQuery({
    queryKey: ['/api/instance'],
    queryFn: () => api.read('/api/instance'),
  });
  if (data === undefined) {
    return (
      <Page>
        <p role="status">{messages.loading}</p>
      </Page>
    );
  }
  return data.type === 'ok' ? (
    <About instance={data.value} />
  ) : (
    <NotShown outcome={data} again={() => void refetch()} />
  );
}

function About({ instance }: { instance: Instance }) {
  const messages = useMessages();
  const names = new Intl.DisplayNames([useLanguage()], { type: 'language' });
  const languages = instance.languages.map((tag) => names.of(tag) ?? tag);
  return (
    <Page title={instance.name}>
      <Facts
        facts={[
          [messages.languages, languages.join(', ')],
          [messages.version, String(instance.api.newest)],
        ]}
      />
    </Page>
  );
}

type NotOk = Exclude<Outcome<Instance>, { type: 'ok' }>;

function NotShown({ outcome, again }: { outcome: NotOk; again: () => void }) {
  const messages = useMessages();
  const text = (): string => {
    if (outcome.type === 'offline') {
      return messages.offline;
    }
    return outcome.problem.code === 'not_set_up'
      ? messages.notSetUp
      : messages.problem(outcome.problem.reference);
  };
  return (
    <Page>
      <p role="alert">{text()}</p>
      <Button onPress={again}>{messages.tryAgain}</Button>
    </Page>
  );
}
