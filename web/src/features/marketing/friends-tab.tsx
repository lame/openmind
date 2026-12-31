import type { ReactNode } from 'react';
import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { type Cents, cents, ZERO } from '../../domain/cents.ts';
import { offOf } from '../../domain/discount.ts';
import { amountOf, amountText, moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { canFor, useMe } from '../../parts/me.ts';
import { useOffText } from '../../parts/off.ts';
import { Shown } from '../../parts/shown.tsx';
import { Tick } from '../../ui/field.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';

type Result = Schemas['ReferralResult'];

/** What bringing a friend gives, and what came of it. */
export function FriendsTab() {
  const texts = useMessages().referralsPage;
  const sets = canFor(useMe(), 'offer.edit', null);
  return (
    <Section title={texts.heading}>
      <Note>{texts.mean}</Note>
      <Shown reading={useRead('/api/v1/marketing/referrals')}>
        {({ items }) => (
          <List>
            {items.map((one) => (
              <Item
                key={one.merchant_id}
                actions={
                  sets && (
                    <OpenForm label={texts.set} said={texts.setOf(one.merchant_name)}>
                      {(close, cancel) => <OfferForm one={one} onDone={close} cancel={cancel} />}
                    </OpenForm>
                  )
                }
              >
                <strong>{one.merchant_name}</strong>
                <Offer one={one} />
                <Note>{one.friends + one.rewarded === 0 ? texts.nobody : <Came one={one} />}</Note>
              </Item>
            ))}
          </List>
        )}
      </Shown>
      {!sets && <Note>{texts.whoSets}</Note>}
    </Section>
  );
}

function Offer({ one: { offer, currency } }: { one: Result }) {
  const texts = useMessages().referralsPage;
  const language = useLanguage();
  const offText = useOffText();
  if (offer?.is_on !== true) {
    return <Note>{texts.isOff}</Note>;
  }
  const gives = texts.gives(
    offText(offer.off, currency),
    moneyText(offer.reward, currency, language),
  );
  return (
    <Note>
      {texts.isOn} · {gives}
    </Note>
  );
}

function Came({ one }: { one: Result }) {
  const texts = useMessages().referralsPage;
  const language = useLanguage();
  const { friends, rewarded, income, given, rewards, currency } = one;
  const money = (amount: Cents) => moneyText(amount, currency, language);
  return [
    texts.friends(friends, friends.toLocaleString(language)),
    texts.income(money(income)),
    texts.given(money(given)),
    texts.rewards(money(rewards), rewarded, rewarded.toLocaleString(language)),
  ].join(' · ');
}

/** As someone types it. */
const typedOff = (off: Schemas['CodeOff'], currency: string): string =>
  off.type === 'percent' ? `${off.bps / 100}%` : amountText(off.amount, currency);

function OfferForm({
  one: { merchant_id, currency, offer },
  onDone,
  cancel,
}: {
  one: Result;
  onDone: () => void;
  cancel: ReactNode;
}) {
  const texts = useMessages().referralsPage;
  return (
    <ActForm
      path="/api/v1/marketing/referrals/set-offer"
      version={offer?.version ?? 0}
      needs={() => ['off', 'reward']}
      misfits={(typed) => [
        ...(offOf(typed.text('off'), currency) === null ? ['off'] : []),
        ...((amountOf(typed.text('reward'), currency) ?? ZERO) === 0 ? ['reward'] : []),
      ]}
      read={(typed, version) => ({
        merchant_id,
        version,
        is_on: typed.isOn('is_on'),
        off: offOf(typed.text('off'), currency) ?? { type: 'percent', bps: 0 },
        reward: amountOf(typed.text('reward'), currency) ?? ZERO,
      })}
      onDone={onDone}
      more={cancel}
    >
      <Tick name="is_on" label={texts.on} on={offer?.is_on ?? true} />
      <TextField
        name="off"
        label={texts.off(currency)}
        hint={texts.offHint(amountText(cents(1_000), currency))}
        value={offer == null ? '' : typedOff(offer.off, currency)}
      />
      <TextField
        name="reward"
        label={texts.reward(currency)}
        hint={texts.rewardHint}
        value={offer == null ? '' : amountText(offer.reward, currency)}
      />
    </ActForm>
  );
}
