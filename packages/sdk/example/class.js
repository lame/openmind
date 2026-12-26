import { bookingFlow, mountPaymentBox, openmind } from 'https://book.example.com/sdk/v1.js';

const place = document.querySelector('#book');
const studio = openmind('https://book.example.com');
const flow = bookingFlow(studio, {
  type: 'class',
  studioId: place.dataset.studio,
  sessionId: place.dataset.session,
});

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

/** What is for sale here, by name and price. */
const offers = async (ids) => {
  const products = await studio.read('/api/v1/products');
  const known = products.type === 'ok' ? products.value.items : [];
  return known
    .filter(({ product_id }) => ids.includes(product_id))
    .map(({ product_id, copy }) =>
      button(`Buy: ${(copy.en ?? Object.values(copy)[0]).name}`, () => flow.buy(product_id)),
    );
};

/** What can be done by someone who is signed in. */
const choices = async ({ outlook, state, offers: ids }) => {
  if (outlook === 'can_wait') return [button('Wait for a place', () => flow.wait())];
  if (outlook === 'pay_now' || state === 'held') return offers(ids);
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
  asking: () => [say('Your bank is still working on it.'), button('Look again', () => flow.look())],
  done: ({ booking }) => [say(booking ? 'You are booked.' : 'You have your pass, but no place.')],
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
    const alert = say(
      failure.type === 'problem'
        ? `That did not work (${failure.problem.code}).`
        : 'No connection.',
    );
    alert.setAttribute('role', 'alert');
    place.append(alert);
    if (step.type === 'pay') alert.append(button('Look again', () => flow.look()));
  }
});

await flow.begin();
