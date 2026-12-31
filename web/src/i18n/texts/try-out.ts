import { both } from '../both.ts';

/** Only a try-out studio shows these, so they are loaded only there. */
export const tryOut = both(
  {
    number: 'Card number',
    hint: 'No real card works here. Type one of these:',
    unknown: 'This is none of the four cards of a try-out. No real card works here.',
    declined: 'The card was declined. Type another one.',
    refused: 'The bank said no, so nothing was paid or saved.',
    cards: {
      good: 'is paid',
      empty: 'is declined',
      careful: 'the bank asks first',
      late: 'is paid, but we hear of it late',
    },
    bank: 'A made-up bank',
    asks: 'Is it you who is paying?',
    yes: 'Yes, it is me',
    no: 'No',
    person: 'I am a person (made up)',
  },
  {
    number: 'Número de tarjeta',
    hint: 'Aquí no funciona ninguna tarjeta real. Escribe una de estas:',
    unknown: 'No es una de las cuatro tarjetas de prueba. Aquí no funciona ninguna tarjeta real.',
    declined: 'La tarjeta fue rechazada. Escribe otra.',
    refused: 'El banco dijo que no, así que no se pagó ni se guardó nada.',
    cards: {
      good: 'se paga',
      empty: 'se rechaza',
      careful: 'el banco pregunta primero',
      late: 'se paga, pero nos enteramos tarde',
    },
    bank: 'Un banco inventado',
    asks: '¿Eres tú quien está pagando?',
    yes: 'Sí, soy yo',
    no: 'No',
    person: 'Soy una persona (inventada)',
  },
);
