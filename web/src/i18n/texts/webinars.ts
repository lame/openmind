import { both } from '../both.ts';

export const webinars = both(
  {
    title: 'Webinars',
    none: 'No webinar is planned right now.',
    when: (day: string, from: string, to: string) => `${day}, ${from} to ${to}`,
    yourTime: (time: string) => `${time} where you are`,
    spoken: (language: string) => `In ${language}`,
    gift: (minutes: number, name: string) => `Stay ${minutes} minutes and you can get: ${name}.`,
    giftNew: 'It is for people who are new here.',
    signUp: 'Sign up',
    why: 'You get a link of your own by email, and nothing to install.',
    givenName: 'First name',
    familyName: 'Last name',
    email: 'Email',
    news: 'Send me news and offers by email. I can stop them at any time.',
    full: 'Full',
    states: {
      in: 'You are signed up. Your link is on its way by email. If it does not come in a few minutes, look among your spam.',
      full: 'All seats are taken. If you had signed up before, your link is on its way to you again.',
      over: 'This webinar is over.',
    },
  },
  {
    title: 'Seminarios en línea',
    none: 'Por ahora no hay ningún seminario en línea planeado.',
    when: (day: string, from: string, to: string) => `${day}, de ${from} a ${to}`,
    yourTime: (time: string) => `${time} donde estás`,
    spoken: (language: string) => `En ${language}`,
    gift: (minutes: number, name: string) =>
      `Quédate ${minutes} minutos y puedes recibir: ${name}.`,
    giftNew: 'Es para personas nuevas aquí.',
    signUp: 'Inscribirme',
    why: 'Recibes un enlace propio por correo, y no hay que instalar nada.',
    givenName: 'Nombre',
    familyName: 'Apellido',
    email: 'Correo electrónico',
    news: 'Envíenme novedades y ofertas por correo. Puedo pararlas cuando quiera.',
    full: 'Lleno',
    states: {
      in: 'Te inscribiste. Tu enlace va en camino por correo. Si no llega en unos minutos, mira en el correo no deseado.',
      full: 'Ya no quedan lugares. Si ya te habías inscrito, te enviamos tu enlace otra vez.',
      over: 'Este seminario ya terminó.',
    },
  },
);
