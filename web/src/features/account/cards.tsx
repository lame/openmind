import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { Shown } from '../../parts/shown.tsx';
import { usePlatform } from '../../platform/platform.ts';
import { Button, Item, List, Note, Row, Section } from '../../ui/page.tsx';

type Card = Schemas['SavedCard'];

/** Such as "Visa •••• 4242". */
export const cardText = ({ brand, last4 }: Pick<Card, 'brand' | 'last4'>): string =>
  `${brand.slice(0, 1).toUpperCase()}${brand.slice(1)} •••• ${last4}`;

export function Cards() {
  const texts = useMessages().ownedPage;
  return (
    <Section title={texts.cards}>
      <Shown reading={useRead('/api/v1/payment-methods')}>
        {({ items }) => (
          <List>
            {items.map((card) => (
              <OneCard key={card.card_id} card={card} />
            ))}
          </List>
        )}
      </Shown>
      <AddCard />
    </Section>
  );
}

function OneCard({ card }: { card: Card }) {
  const messages = useMessages();
  const texts = messages.ownedPage;
  const name = cardText(card);
  const input = { card_id: card.card_id };
  const facts = [
    card.expires == null ? '' : texts.ends(card.expires),
    card.is_in_use ? texts.inUse : '',
  ].filter((fact) => fact !== '');
  return (
    <Item
      actions={
        <>
          {!card.is_in_use && (
            <OpenForm label={texts.use} said={texts.useThis(name)} title={name}>
              {(close, cancel) => (
                <ActForm
                  path="/api/v1/payment-methods/use"
                  read={() => input}
                  submit={texts.use}
                  onDone={close}
                  more={cancel}
                >
                  <p>{texts.useWhy}</p>
                </ActForm>
              )}
            </OpenForm>
          )}
          <OpenForm label={messages.remove} said={texts.removeThis(name)} title={name}>
            {(close, cancel) => (
              <ActForm
                path="/api/v1/payment-methods/remove"
                read={() => input}
                submit={messages.remove}
                onDone={close}
                more={cancel}
              >
                {card.is_in_use && <p>{texts.removeWhy}</p>}
              </ActForm>
            )}
          </OpenForm>
        </>
      }
    >
      {name}
      {facts.length > 0 && <Note>{facts.join(' · ')}</Note>}
    </Item>
  );
}

/** A card is saved with the business of a studio, so each studio has its own button. */
function AddCard() {
  const texts = useMessages().ownedPage;
  const { leave } = usePlatform();
  const { outcome } = useRead('/api/v1/studios');
  const studios = outcome?.type === 'ok' ? outcome.value.items : [];
  return (
    <Row>
      {studios.map(({ studio_id, name }) => (
        <Button
          key={studio_id}
          quiet
          onPress={() => {
            leave(`/pay/card/${studio_id}`);
          }}
        >
          {studios.length > 1 ? `${texts.addCard} · ${name}` : texts.addCard}
        </Button>
      ))}
    </Row>
  );
}
