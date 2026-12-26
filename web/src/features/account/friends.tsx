import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActButton } from '../../parts/act.tsx';
import { CopyButton } from '../../parts/copy-button.tsx';
import { useOffText } from '../../parts/off.ts';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';

type Mine = Schemas['MyReferrals'];

/** The link to pass on, and what came of it. Nothing where no studio offers it. */
export function Friends() {
  const texts = useMessages().referralsPage;
  return (
    <Shown reading={useRead('/api/v1/me/referrals')}>
      {({ code, link, items }) =>
        items.length === 0 ? null : (
          <Section title={texts.title}>
            <List>
              {items.map((one) => (
                <Item key={one.merchant_id}>
                  <Promise one={one} areMany={items.length > 1} />
                </Item>
              ))}
            </List>
            {items.some(({ offer }) => offer != null) && (
              <Link code={code ?? ''} link={link ?? ''} />
            )}
          </Section>
        )
      }
    </Shown>
  );
}

function Promise({ one, areMany }: { one: Mine['items'][number]; areMany: boolean }) {
  const texts = useMessages().referralsPage;
  const language = useLanguage();
  const offText = useOffText();
  const { offer, currency, waiting, rewarded, rewards } = one;
  const promise =
    offer == null
      ? texts.over
      : texts.promise(offText(offer.off, currency), moneyText(offer.reward, currency, language));
  const facts = [
    waiting === 0 ? '' : texts.waiting(waiting),
    rewarded === 0 ? '' : texts.came(rewarded),
    rewarded === 0 ? '' : texts.earned(moneyText(rewards, currency, language)),
  ].filter((fact) => fact !== '');
  return (
    <>
      {areMany ? texts.at(one.merchant_name, promise) : promise}
      {facts.length > 0 && <Note>{facts.join(' · ')}</Note>}
    </>
  );
}

function Link({ code, link }: { code: string; link: string }) {
  const texts = useMessages().referralsPage;
  if (code === '') {
    return (
      <ActButton path="/api/v1/me/referrals/start" input={{}}>
        {texts.start}
      </ActButton>
    );
  }
  return (
    <>
      <Note>{texts.share}</Note>
      <p>{link}</p>
      <CopyButton text={link} label={texts.copyLink} />
      <p>{texts.code(code)}</p>
      <CopyButton text={code} label={texts.copyCode(code)} />
    </>
  );
}
