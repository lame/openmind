import { both } from '../both.ts';

export const readers = both(
  {
    title: 'Card reader',
    which: 'Which reader',
    send: (price: string) => `Ask for a card, ${price}`,
    asks: (price: string, reader: string) =>
      `${reader} asks for a card for ${price}. The sale is paid once the card was taken.`,
    begins: (reader: string) => `One moment, ${reader} is told to ask for a card.`,
    looks: 'One moment, we ask what became of the card.',
    stop: 'Stop asking for a card',
    stopping: 'One moment, the reader is stopped.',
    failures: {
      declined: 'The card was declined.',
      declined_for_good: 'The card was declined, and will not be taken another time either.',
      needs_person: 'The bank wants more than this card. Try another one.',
      not_taken: 'The reader could not be asked. No money was taken.',
      given_up: 'It was stopped before a card was taken.',
      sent_back:
        'The card was taken, but what was sold can no longer be given. The money goes back to it.',
      reader_off: 'The reader is off, or has no network. No money was taken.',
      reader_busy: 'The reader is at work for something else. No money was taken.',
      not_known:
        'We could not see what became of the card. Look in Stripe before you take money another way.',
    },
    readers: 'Card readers',
    readersWhy:
      'Set a reader up in Stripe first, under Terminal. Then say here in which studio it stands, and the desk can ask for a card on it.',
    none: 'There is no reader in this Stripe account yet.',
    noAnswer: {
      no_account: 'Connect Stripe first.',
      no_right:
        'The key may not use readers. In Stripe, let it write Terminal readers, or enter a new key that may.',
      not_now: 'Stripe did not answer, so this may not be all of them.',
    },
    isOn: 'On',
    isOff: 'Off, or without network',
    nowhere: 'Not used here yet',
    standsIn: (studio: string) => `Stands in ${studio}`,
    where: 'Where it stands',
    place: 'Use it there',
    remove: 'No longer use it',
    removeThis: (name: string) => `No longer use it: ${name}`,
  },
  {
    title: 'Lector de tarjetas',
    which: 'Qué lector',
    send: (price) => `Pedir la tarjeta, ${price}`,
    asks: (price, reader) =>
      `${reader} pide una tarjeta para ${price}. La venta queda pagada cuando la acepte.`,
    begins: (reader) => `Un momento, le estamos diciendo a ${reader} que pida una tarjeta.`,
    looks: 'Un momento, estamos viendo qué pasó con la tarjeta.',
    stop: 'Dejar de pedir la tarjeta',
    stopping: 'Un momento, el lector se está deteniendo.',
    failures: {
      declined: 'La tarjeta fue rechazada.',
      declined_for_good: 'La tarjeta fue rechazada, y tampoco servirá otra vez.',
      needs_person: 'El banco pide algo más que esta tarjeta. Prueba con otra.',
      not_taken: 'No se pudo usar el lector. No se cobró nada.',
      given_up: 'Se detuvo antes de aceptar una tarjeta.',
      sent_back:
        'Se cobró la tarjeta, pero lo que se vendió ya no se puede entregar. El dinero vuelve a ella.',
      reader_off: 'El lector está apagado o no tiene red. No se cobró nada.',
      reader_busy: 'El lector está ocupado con otra cosa. No se cobró nada.',
      not_known:
        'No pudimos ver qué pasó con la tarjeta. Míralo en Stripe antes de cobrar de otra forma.',
    },
    readers: 'Lectores de tarjetas',
    readersWhy:
      'Primero configura el lector en Stripe, en Terminal. Después di aquí en qué estudio está, y en recepción se podrá pedir la tarjeta con él.',
    none: 'Todavía no hay ningún lector en esta cuenta de Stripe.',
    noAnswer: {
      no_account: 'Primero conecta Stripe.',
      no_right:
        'La clave no puede usar lectores. En Stripe, permítele escribir en los lectores de Terminal, o escribe una clave nueva que pueda.',
      not_now: 'Stripe no respondió, así que quizá no están todos.',
    },
    isOn: 'Encendido',
    isOff: 'Apagado o sin red',
    nowhere: 'Aquí todavía no se usa',
    standsIn: (studio) => `Está en ${studio}`,
    where: 'Dónde está',
    place: 'Usarlo ahí',
    remove: 'Dejar de usarlo',
    removeThis: (name) => `Dejar de usarlo: ${name}`,
  },
);
