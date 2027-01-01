import { useState } from 'react';
import { useRead } from '../../api/hooks.ts';
import { moneyText } from '../../domain/money.ts';
import { useLanguage, useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { CreditList } from '../../parts/credit.tsx';
import { TextField } from '../../parts/form.tsx';
import { BoughtCard } from '../../parts/gift-cards.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';

/** What the person has to spend, and a way to add a gift card to it. */
export function OwnCredit() {
  const texts = useMessages().creditPage;
  const language = useLanguage();
  const [added, setAdded] = useState('');
  return (
    <Section title={texts.title}>
      <Shown reading={useRead('/api/v1/me/credit')}>
        {({ items }) => <CreditList items={items} />}
      </Shown>
      {added !== '' && <p role="status">{texts.added(added)}</p>}
      <OpenForm label={texts.useCard}>
        {(close, cancel) => (
          <ActForm
            path="/api/v1/gift-cards/use"
            submit={texts.useCard}
            needs={() => ['code']}
            read={(typed) => ({ code: typed.text('code') })}
            onDone={({ amount, currency }) => {
              setAdded(moneyText(amount, currency, language));
              close();
            }}
            more={cancel}
          >
            <Note>{texts.useWhy}</Note>
            <TextField name="code" label={texts.code} hint={texts.codeHint} autoComplete="off" />
          </ActForm>
        )}
      </OpenForm>
    </Section>
  );
}

/** Those that nobody has used yet, with their codes. */
export function OwnGiftCards() {
  const texts = useMessages().creditPage;
  const language = useLanguage();
  return (
    <Shown reading={useRead('/api/v1/me/orders')}>
      {({ items }) => {
        const cards = items.flatMap(({ lines, currency }) =>
          lines.flatMap(({ gift_card, total }) =>
            gift_card?.state === 'active' || gift_card?.stopped === true
              ? [{ card: gift_card, total, currency }]
              : [],
          ),
        );
        return cards.length === 0 ? null : (
          <Section title={texts.cards}>
            <List>
              {cards.map(({ card, total, currency }) => (
                <Item key={card.gift_card_id}>
                  {texts.cardOf(moneyText(total, currency, language))}
                  <BoughtCard card={card} showsCode />
                </Item>
              ))}
            </List>
          </Section>
        );
      }}
    </Shown>
  );
}
