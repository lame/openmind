# The kit for a studio's own website

Sign-in, booking and buying on the studio's website, without leaving it. It has no look and no texts: you draw every step. It needs no framework, no key and no server, so it works on static sites too.

The owner first lists the address of the website in Openmind, at `/settings/websites`. Until then the calls answer `not_listed`.

## A class or a pass, from the choice to "you are booked"

Put this into the page, with the ids from `/api/v1/schedule`. In place of `book.example.com` comes the address of the studio's Openmind.

```html
<div id="book" data-studio="stu_…" data-session="ses_…"></div>
<script type="module" src="/class.js"></script>
```

For a pass or a membership, `data-product` with an id from `/api/v1/products` comes in place of `data-session`. `class.js`, whole and tested. Change the words and the look as you like:

```js
import { bookingFlow, mountPaymentBox, nextOf, openmind } from 'https://book.example.com/sdk/v1.js';

const place = document.querySelector('#book');
const studio = openmind('https://book.example.com');
const { studio: studioId, session: sessionId, product } = place.dataset;
// A class, or something that is sold, such as a pass.
const flow = bookingFlow(
  studio,
  product
    ? { type: 'products', studioId, lines: [{ product_id: product }] }
    : { type: 'class', studioId, sessionId },
);

const say = (text) => {
  const line = document.createElement('p');
  line.textContent = text;
  return line;
};
const button = (label, press) => {
  const made = document.createElement('button');
  made.type = 'button';
  made.textContent = label;
  made.addEventListener('click', press);
  return made;
};
/** A form with these fields, that hands over what was typed. */
const form = (fields, submit, send) => {
  const made = document.createElement('form');
  for (const [name, label, type = 'text', autocomplete = 'on'] of fields) {
    const field = document.createElement('label');
    const input = document.createElement('input');
    Object.assign(input, { name, type, autocomplete, required: true });
    field.append(label, input);
    made.append(field);
  }
  const go = button(submit);
  go.type = 'submit';
  made.append(go);
  made.addEventListener('submit', (event) => {
    event.preventDefault();
    send(Object.fromEntries(new FormData(made)));
  });
  return made;
};
const link = (label, url) =>
  Object.assign(document.createElement('a'), { textContent: label, href: url });

/** Amounts are whole cents. This only moves the point, so nothing is rounded. */
const money = (cents, currency) =>
  new Intl.NumberFormat('en', { style: 'currency', currency, minimumFractionDigits: 2 }).format(
    `${cents}e-2`,
  );

/** Name and price, and for a membership what the visitor agrees to. */
const describe = ({ copy, price, new_client_price: first, currency, tax_mode, terms }) => {
  const { name } = copy.en ?? Object.values(copy)[0];
  const tax = tax_mode === 'exclusive' ? ' plus tax' : '';
  const prices = [
    price != null && `${money(price, currency)}${tax}`,
    first != null && `${money(first, currency)}${tax} for new clients`,
  ].filter(Boolean);
  const { type, every } = terms;
  const time = every?.count === 1 ? every.type.slice(0, -1) : `${every?.count} ${every?.type}`;
  const charged =
    type === 'membership'
      ? ` Charged every ${time} until you end it. Your card is kept for that.`
      : '';
  return `${name}, ${prices.join(', ')}.${charged}`;
};

/** What is for sale here, each with a button. */
const offers = async (ids, buy) => {
  const products = await studio.read('/api/v1/products');
  const known = products.type === 'ok' ? products.value.items : [];
  return known
    .filter(({ product_id }) => ids.includes(product_id))
    .flatMap((one) => [say(describe(one)), button('Buy', () => buy(one.product_id))]);
};

/** The sentence for visitors that Openmind has for each problem. */
const sentence = async ({ code, params = {}, reference }) => {
  const known = await fetch(`${studio.address}/developers/problems.json`)
    .then((answer) => answer.json())
    .catch(() => ({ codes: [] }));
  const { say: said } = known.codes.find((one) => one.code === code) ?? {};
  const facts = { ...params, reference };
  return (said?.en ?? 'That did not work.').replace(/\{(\w+)\}/g, (_, name) => facts[name] ?? '');
};
/** What to say, and where to go when this page can't help. */
const explain = async (failure) => {
  const next = nextOf(failure);
  if (next === 'tell_builder') console.error(failure);
  if (failure.type !== 'problem') {
    return [next === 'wait' ? 'No connection. Please try again.' : 'This page is not set up yet.'];
  }
  const { problem } = failure;
  const ours = problem.params?.url ?? studio.address;
  const isElsewhere = next === 'go_to_instance' || next === 'give_up';
  return [await sentence(problem), ...(isElsewhere ? [link('Go on', ours)] : [])];
};

/** What can be done by someone who is signed in. */
const choices = async ({ outlook, state, offers: ids }) => {
  if (outlook === 'can_wait') return [button('Wait for a place', () => flow.wait())];
  if (outlook === 'pay_now' || state === 'held') return offers(ids, (id) => flow.buy(id));
  if (outlook === 'uses_pass') return [button('Book with my pass', () => flow.book())];
  if (outlook === 'pay_at_desk') return [button('Book, and pay at the studio', () => flow.book())];
  return [button('Take the place', () => flow.book())];
};

const WHY = {
  order_over: 'The time to pay is over. Nothing was taken.',
  money_goes_back: 'The payment came too late, so the money goes back to you.',
  not_possible: 'This class cannot be booked now.',
};

const draw = {
  choose: () => [button('Try again', () => flow.begin())],
  who: () => [
    form([['email', 'Email', 'email', 'email']], 'Go on', ({ email }) => flow.email(email)),
  ],
  code: ({ email }) => [
    say(`We sent a code to ${email}.`),
    form([['code', 'Code', 'text', 'one-time-code']], 'Go on', ({ code }) => flow.code(code)),
    button('Send another code', () => flow.email(email)),
  ],
  name: () => [
    form(
      [
        ['given_name', 'First name', 'text', 'given-name'],
        ['family_name', 'Last name', 'text', 'family-name'],
      ],
      'Go on',
      (name) => flow.name(name),
    ),
  ],
  how: ({ options }) => choices(options),
  order: () => offers([product], () => flow.order()),
  asking: () => [say('Your bank is still working on it.'), button('Look again', () => flow.look())],
  done: ({ booking }) => [
    say(
      booking
        ? 'You are booked.'
        : product
          ? 'Thank you, it is yours.'
          : 'You have your pass, but no place.',
    ),
  ],
  waiting: () => [say('You are in line for a place.')],
  elsewhere: ({ url }) => [link('Go on', url)],
  stopped: ({ why }) => [
    say(WHY[why.type] ?? 'This is not possible now.'),
    button('Begin again', () => flow.begin()),
  ],
};

let shown;
let box;

/** The box stays while it is the same order, or the visitor would lose what they typed. */
const showBox = ({ order, box: ticket }) => {
  if (box?.order === order.order_id) return;
  place.replaceChildren(button('Give up', () => flow.leave()));
  const { remove } = mountPaymentBox(place, ticket, {
    on: ({ type, url }) => {
      // It never says "paid". The server knows.
      if (type === 'look_now' || type === 'over') flow.look();
      if (type === 'continue_outside') place.append(link('Pay on our page', url));
    },
  });
  box = { order: order.order_id, remove };
};

flow.subscribe(async ({ step, isBusy, failure }) => {
  place.setAttribute('aria-busy', String(isBusy));
  if (step !== shown) {
    shown = step;
    if (step.type === 'pay') {
      showBox(step);
    } else {
      box?.remove();
      box = undefined;
      // A later release may have steps that this page does not know.
      const parts = await (draw[step.type]?.(step) ?? [link('Go on', studio.address)]);
      if (step !== shown) return;
      place.replaceChildren(...parts);
    }
  }
  place.querySelector('[role=alert]')?.remove();
  if (failure) {
    const alert = document.createElement('p');
    alert.append(...(await explain(failure)));
    if (step !== shown) return;
    place.querySelector('[role=alert]')?.remove();
    alert.setAttribute('role', 'alert');
    place.append(alert);
    if (step.type === 'pay') alert.append(button('Look again', () => flow.look()));
  }
});

await flow.begin();
```

## The steps

`flow.subscribe` tells of every change: `step`, `isBusy` and `failure`. While it is busy, other calls are ignored. A `failure` is of the last try. The step stays, or is brought up to date, and the visitor can try again.

| Step | Draw | Then call |
|---|---|---|
| `choose` | Nothing yet. With a `failure`, "try again" | `begin()` |
| `who` | A field for the email address | `email(address)` |
| `code` | A field for the code that we sent, and "send another" | `code(typed)`, `email(address)` |
| `name` | First and last name, for someone new | `name({ given_name, family_name })` |
| `how` | For a class, by `options.outlook`, below | `book()`, `book(passId)`, `buy(productId)`, `wait()` |
| `order` | For `products`: what they buy, with a button | `order()` |
| `pay` | The payment box, and `keptUntil` if a place is kept | `look()` when the box says `look_now` or `over`, `leave()` to give up |
| `asking` | "Your bank is still working on it" | `look()` in a few seconds |
| `done` | "You are booked". Without `booking`, they have what they bought, but no place | |
| `waiting` | "You are in line". With `order`, they paid too late for a place, and have the pass | |
| `elsewhere` | A link to `url`, on our own page | |
| `stopped` | Why, by `why.type`, below | `begin()` |

| `options.outlook` | It means |
|---|---|
| `uses_pass` | `book()` books with the best pass. `options.passes` lists all, each with a `problem` if it can't be used here |
| `pay_at_desk` | `book()` books, and they pay when they come |
| `pay_now` | `buy(id)` with one of `options.offers`, which are ids. Names and prices are in `/api/v1/products` |
| `can_wait` | It is full. `wait()` puts them in line |
| `booked` | By `options.state`: `held` is a place kept until they `buy`, `offered` is a free place that they take with `book()` |

| `why.type` | It means |
|---|---|
| `not_possible` | `code` says why, such as `no_usable_pass`: then sell one with a flow for `products`. With `opensAt`, it is only too early |
| `order_over` | The time to pay is over, or the order was given up. Nothing was taken |
| `money_goes_back` | It was paid too late to give anything for it. The money goes back by itself |

**Later releases only add.** A step, an outlook, a reason or a code that you don't know can come. Then link to the studio's own pages, at `studio.address`, as the example does.

**Something without a class:** `bookingFlow(studio, { type: 'products', studioId, lines: [{ product_id }] })`. A discount code goes along as `order({ code })` or `buy(id, { code })`.

**A reload in the middle of paying:** `begin()` goes on with the same order, for as long as the tab is open.

**Someone with a second factor** signs in on our page: `elsewhere` leads there, in the same tab, and back to the page they were on. There `begin()` signs them in. A page without a flow calls `await studio.signIn.comeBack()`.

## The look of the box

`mountPaymentBox(element, box, { on, look, language, title })`. `look` holds values, not CSS: `{ text, background, accent, fontSize, corner, font, labels }`, with colours such as `#663399`, `font` as `sans`, `serif` or `system`, and `labels` as `above` or `inside`. A look that can't be read is refused, and the box keeps its own.

## Everything else

`studio.read(path, input)` and `studio.act(path, input)` make any call that a website may make. The list is in `/developers/sites-openapi.json` of the instance. They never throw. The answer has a `type`: `ok` with a `value`, `problem` with a `problem.code`, `offline`, or `not_listed`.

```js
const classes = await studio.read('/api/v1/schedule', {
  studio_id: 'stu_…',
  from: '2027-01-05',
  to: '2027-01-12',
});
```

`nextOf(failure)` says what a page does after a failure: `sign_in`, `ask_again`, `wait`, `correct`, `go_to_instance`, `other_way`, `tell_builder` or `give_up`. What each means, with a sentence for visitors for each code, is in `/developers/problems.json` of the instance.

- **Never believe the box that something was paid.** It says "look now", and `look()` asks the server.
- **Never put a key of the studio into a page.** Nothing here needs one.
- Money is whole cents, in TypeScript as the type `Cents`: `cents(2500)` makes one, and refuses a part of a cent. Never calculate with `cents / 100`. Times are in UTC, with the studio's time zone beside them.
