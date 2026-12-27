import type { Schemas } from '../../api/client.ts';
import { useRead } from '../../api/hooks.ts';
import { useMessages } from '../../i18n/context.ts';
import { ActForm, OpenForm } from '../../parts/act.tsx';
import { TextField } from '../../parts/form.tsx';
import { Shown } from '../../parts/shown.tsx';
import { Tick } from '../../ui/field.tsx';
import { Item, List, Note, Section } from '../../ui/page.tsx';
import { CardReadersOf } from './card-readers.tsx';

type Seller = Schemas['MerchantCards'];

export function PaymentSettings() {
  const texts = useMessages().settingsPage;
  return (
    <Section title={texts.payments}>
      <p>{texts.cardsWhy}</p>
      <Shown reading={useRead('/api/v1/card-accounts')}>
        {({ items }) => (
          <List>
            {items.map((seller) => (
              <OneSeller key={seller.merchant_id} seller={seller} />
            ))}
          </List>
        )}
      </Shown>
    </Section>
  );
}

function OneSeller({ seller }: { seller: Seller }) {
  const texts = useMessages().settingsPage;
  const { account, merchant_name } = seller;
  const state = account?.state ?? 'removed';
  const isThere = account != null && state !== 'removed';
  return (
    <Item
      actions={
        <>
          <Connect seller={seller} label={isThere ? texts.newKeys : texts.connectStripe} />
          {isThere && <CardReadersOf merchantId={seller.merchant_id} name={merchant_name} />}
          {isThere && <Disconnect connectionId={account.connection_id} />}
        </>
      }
    >
      {merchant_name}
      <Note>{texts.cardStates[state]}</Note>
      {isThere && account.money === 'test' && <Note>{texts.testMoney}</Note>}
    </Item>
  );
}

function Connect({ seller, label }: { seller: Seller; label: string }) {
  const texts = useMessages().settingsPage;
  return (
    <OpenForm label={label} title={seller.merchant_name}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/card-accounts/connect"
          read={(typed) => ({
            merchant_id: seller.merchant_id,
            secret_key: typed.text('secret_key'),
            public_key: typed.text('public_key'),
          })}
          submit={texts.connectStripe}
          onDone={close}
          more={cancel}
        >
          <TextField
            name="secret_key"
            required
            type="password"
            label={texts.secretKey}
            hint={texts.secretKeyHint}
            autoComplete="off"
          />
          <TextField
            name="public_key"
            required
            label={texts.publicKey}
            hint={texts.publicKeyHint}
            autoComplete="off"
          />
        </ActForm>
      )}
    </OpenForm>
  );
}

function Disconnect({ connectionId }: { connectionId: string }) {
  const texts = useMessages().settingsPage;
  return (
    <OpenForm label={texts.disconnect}>
      {(close, cancel) => (
        <ActForm
          path="/api/v1/card-accounts/disconnect"
          read={(typed) => ({
            connection_id: connectionId,
            even_if_open: typed.isOn('even_if_open'),
          })}
          submit={texts.disconnect}
          onDone={close}
          more={cancel}
        >
          <p>{texts.disconnectWhy}</p>
          <Tick name="even_if_open" label={texts.evenIfOpen} on={false} />
        </ActForm>
      )}
    </OpenForm>
  );
}
