import { both } from '../both.ts';

/** The page behind an email that sent itself. It opens without signing in. */
export const letterPage = both(
  {
    title: 'Your email',
    wrongLink:
      'This link does not work. If it was cut off, open it once more from the email. If not, ask the studio.',
    over: 'There is nothing more to do here. You are always welcome.',
    seeClasses: 'See the next classes',
    freeClass: {
      title: 'Your next visit is on us',
      mean: (name: string, until: string) => `You get: ${name}. You can take it until ${until}.`,
      take: 'Take it',
      taken: 'It is yours. When you book, it is used by itself.',
    },
    moreDays: {
      title: 'More time on your pass',
      mean: (day: string, days: number) =>
        `Your pass is good until ${day}. You can have ${days} more ${days === 1 ? 'day' : 'days'}, once.`,
      take: (days: number) => (days === 1 ? 'Add 1 day' : `Add ${days} days`),
      taken: (day: string) => `Done. Your pass is now good until ${day}.`,
    },
    whatHope: 'What do you hope for?',
    whyAway: 'What got in the way?',
    noNeed: 'Only if you like. The studio reads it.',
    choose: 'Your answer',
    note: 'Anything you want to add',
    noteHint: 'You can leave this empty.',
    send: 'Send it',
    thanks: 'Thank you',
    answered: 'Your answer is with the studio.',
    answerAgain: 'Change my answer',
    languageTitle: 'Language of your emails',
    languageNow: (language: string) => `Now: ${language}`,
  },
  {
    title: 'Tu correo',
    wrongLink:
      'Este enlace no funciona. Si está cortado, ábrelo otra vez desde el correo. Si no, pregunta en el estudio.',
    over: 'Aquí ya no hay nada más que hacer. Siempre hay lugar para ti.',
    seeClasses: 'Ver las próximas clases',
    freeClass: {
      title: 'Tu próxima visita va por nuestra cuenta',
      mean: (name, until) => `Recibes: ${name}. Puedes aceptarla hasta el ${until}.`,
      take: 'Aceptarla',
      taken: 'Ya es tuya. Cuando reserves, se usa sola.',
    },
    moreDays: {
      title: 'Más tiempo en tu pase',
      mean: (day, days) =>
        `Tu pase vale hasta el ${day}. Puedes tener ${days} ${days === 1 ? 'día' : 'días'} más, una sola vez.`,
      take: (days) => (days === 1 ? 'Agregar 1 día' : `Agregar ${days} días`),
      taken: (day) => `Listo. Tu pase vale ahora hasta el ${day}.`,
    },
    whatHope: '¿Qué esperas de tus clases?',
    whyAway: '¿Qué te lo impidió?',
    noNeed: 'Solo si quieres. Lo lee el estudio.',
    choose: 'Tu respuesta',
    note: 'Algo que quieras agregar',
    noteHint: 'Puedes dejarlo vacío.',
    send: 'Enviar',
    thanks: 'Gracias',
    answered: 'El estudio ya tiene tu respuesta.',
    answerAgain: 'Cambiar mi respuesta',
    languageTitle: 'Idioma de tus correos',
    languageNow: (language) => `Ahora: ${language}`,
  },
);
