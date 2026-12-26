import type { Schemas } from '../api/client.ts';
import type { Typed } from '../domain/typed.ts';
import { momentText } from '../domain/days.ts';
import { useLanguage, useMessages } from '../i18n/context.ts';
import { Item, List, Note } from '../ui/page.tsx';
import { ActButton } from './act.tsx';
import { ChoicesField, SelectField } from './form.tsx';

type Grant = Schemas['GrantInfo'];
type ApiScope = Schemas['ApiScope'];

/** Which programs act for people, each with a way to stop it. */
export function GrantList({
  grants,
  everyone = false,
}: {
  grants: readonly Grant[];
  everyone?: boolean;
}) {
  const texts = useMessages().programsPage;
  const language = useLanguage();
  if (grants.length === 0) {
    return <Note>{texts.none}</Note>;
  }
  return (
    <>
      <List>
        {grants.map((one) => (
          <Item
            key={one.api_grant_id}
            actions={
              <ActButton
                path="/api/v1/agents/grants/end"
                input={{ api_grant_id: one.api_grant_id }}
              >
                {texts.stop}
              </ActButton>
            }
          >
            {everyone ? `${one.program} · ${one.person_name}` : one.program}
            <Note>{one.scopes.map((scope) => texts.scopes[scope]).join(', ')}</Note>
            <Note>
              {texts.until(momentText(one.expires_at, language))} ·{' '}
              {one.last_used_at == null
                ? texts.notUsed
                : texts.used(momentText(one.last_used_at, language))}
            </Note>
          </Item>
        ))}
      </List>
      <ActButton path="/api/v1/agents/grants/stop-all" input={{ everyone }}>
        {texts.stopAll}
      </ActButton>
    </>
  );
}

const DAYS = [7, 30, 90, 365];

/** What a program may do, and for how long. */
export function PowerFields({
  scopes,
  chosen,
}: {
  scopes: readonly ApiScope[];
  chosen: readonly ApiScope[];
}) {
  const texts = useMessages().programsPage;
  return (
    <>
      <ChoicesField
        name="scopes"
        kind="any"
        label={texts.may}
        chosen={chosen}
        choices={scopes.map((scope) => [scope, texts.scopes[scope]])}
      />
      <SelectField
        name="days"
        label={texts.days}
        value="90"
        choices={DAYS.map((days) => [String(days), texts.forDays(days)])}
      />
    </>
  );
}

export const readPower = (typed: Typed, scopes: readonly ApiScope[]) => ({
  scopes: scopes.filter((scope) => typed.all('scopes').includes(scope)),
  days: Number(typed.text('days')),
});
