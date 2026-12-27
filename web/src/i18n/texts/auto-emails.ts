import { both } from '../both.ts';

/** Emails that go to one client by themselves. */
export const autoEmailsPage = both(
  {
    title: 'Emails that send themselves',
    mean: 'Each goes to one client when its moment comes, once, in their own language, during the day at the studio. All are off until you turn them on. Nobody gets two of them within three days, and nobody who said no to news by email gets any.',
    names: {
      first_visit: 'After a first visit',
      pass_ends_soon: 'A pass ends soon',
      pass_ends_last: 'A pass ends, a last reminder',
      stayed_away: 'Someone has not come for a while',
      free_class: 'A free class after a long time',
      bring_friend: 'Bring a friend',
      review: 'Write a review',
    },
    when: {
      first_visit: (days: number) =>
        days === 1 ? 'The day after the first visit' : `${days} days after the first visit`,
      pass_ends_soon: (days: number) =>
        days === 1 ? 'The day before the last pass ends' : `${days} days before the last pass ends`,
      pass_ends_last: (days: number) =>
        days === 1 ? 'The day before the last pass ends' : `${days} days before the last pass ends`,
      stayed_away: (days: number) => `${days} days after the last visit, with nothing booked`,
      free_class: (days: number) =>
        `${days} days after the last visit, with nothing booked, once a year`,
      bring_friend: (visits: number) => `After ${visits} visits in 60 days, once a year`,
      review: (visits: number) => `After ${visits} visits in 60 days, once a year`,
    },
    numbers: {
      first_visit: 'Days after the first visit',
      pass_ends_soon: 'Days before the last pass ends',
      pass_ends_last: 'Days before the last pass ends',
      stayed_away: 'Days after the last visit',
      free_class: 'Days after the last visit',
      bring_friend: 'Visits in the last 60 days',
      review: 'Visits in the last 60 days',
    },
    range: (least: number, most: number) => `From ${least} to ${most}.`,
    isOn: 'On',
    isOff: 'Off',
    sent: (count: number) => `${count} sent in 30 days`,
    taken: (count: number) => `${count} taken in 90 days`,
    look: 'Look at it',
    answers: 'Answers to tap',
    answersHint:
      'One on each line, up to eight, in the same order in each language. Leave them empty to ask nothing. The page also has room for a few words. Ask nothing about health or a stage of life.',
    answered: 'Answers in 90 days',
    answersOf: 'Answers to emails',
    gift: 'What they get for nothing',
    giftHint:
      'A visit or a pack of yours, also one that is not on sale. It is only for the classes it covers. Each client can take it for 30 days after the email.',
    noGift: 'Choose one',
    needsGift: 'It needs what it gives away. Change it to choose a visit or a pack.',
    gives: (name: string) => `It gives away: ${name}.`,
    moreDays: 'More days they can take themselves',
    moreDaysHint: 'With one tap, once for each pass. Leave it empty to offer none. At most 90.',
    givesDays: (days: number) =>
      `They can make their pass last ${days} ${days === 1 ? 'day' : 'days'} longer, once.`,
    turnOn: 'Turn it on',
    turnOff: 'Turn it off',
    onNow: 'It goes out by itself from tomorrow on, until someone turns it off.',
    offNow: 'No more go out, also not those that wait. It keeps its words.',
    offAfter:
      'It is on. After a change it is off, until someone who may approve turns it on again.',
    needsYes: 'It goes only to clients who agreed to news and offers by email.',
    needsNoNo: 'It goes to every client who has not said no to news by email.',
    reach: (people: number, emails: number) =>
      `In the last 30 days it would have been for about ${people} ${people === 1 ? 'client' : 'clients'}. Of them would have got it: about ${emails}.`,
    link: 'Link to where people write reviews',
    linkHint:
      'It starts with https://. Ask everyone in the same way, and give nothing for a review.',
    needsLink: 'It needs the link to where people write reviews. Change it to put that in.',
    button: 'Words before the link',
    passHint:
      'Write {name} for the first name, {left} for what is left on the pass, and {last_day} for its last day.',
    ends: 'At the end come the link, the name and address of the studio, and the way to stop these emails.',
    pauseTitle: 'No more emails like this one',
    pauseMean:
      'We stop writing to you when you have not come for a while. You need not say why. News and offers still come.',
    pauseIt: 'No more emails like this one',
    paused: 'Done. We will not write to you about that again.',
    isPaused: 'You get no emails when you have not come for a while.',
    unpause: 'Get them again',
  },
  {
    title: 'Correos que se envían solos',
    mean: 'Cada uno le llega a un cliente cuando es el momento, una sola vez, en su idioma y durante el día en el estudio. Todos están apagados hasta que los enciendas. Nadie recibe dos en menos de tres días, y quien dijo que no a las novedades por correo no recibe ninguno.',
    names: {
      first_visit: 'Después de la primera visita',
      pass_ends_soon: 'Un pase termina pronto',
      pass_ends_last: 'Un pase termina, último aviso',
      stayed_away: 'Alguien no viene desde hace tiempo',
      free_class: 'Una clase gratis después de mucho tiempo',
      bring_friend: 'Traer a una amiga o un amigo',
      review: 'Escribir una reseña',
    },
    when: {
      first_visit: (days) =>
        days === 1
          ? 'Un día después de la primera visita'
          : `${days} días después de la primera visita`,
      pass_ends_soon: (days) =>
        days === 1
          ? 'Un día antes de que termine el último pase'
          : `${days} días antes de que termine el último pase`,
      pass_ends_last: (days) =>
        days === 1
          ? 'Un día antes de que termine el último pase'
          : `${days} días antes de que termine el último pase`,
      stayed_away: (days) => `${days} días después de la última visita, sin nada reservado`,
      free_class: (days) =>
        `${days} días después de la última visita, sin nada reservado, una vez al año`,
      bring_friend: (visits) => `Después de ${visits} visitas en 60 días, una vez al año`,
      review: (visits) => `Después de ${visits} visitas en 60 días, una vez al año`,
    },
    numbers: {
      first_visit: 'Días después de la primera visita',
      pass_ends_soon: 'Días antes de que termine el último pase',
      pass_ends_last: 'Días antes de que termine el último pase',
      stayed_away: 'Días después de la última visita',
      free_class: 'Días después de la última visita',
      bring_friend: 'Visitas en los últimos 60 días',
      review: 'Visitas en los últimos 60 días',
    },
    range: (least, most) => `De ${least} a ${most}.`,
    isOn: 'Encendido',
    isOff: 'Apagado',
    sent: (count) => `Enviados en 30 días: ${count}`,
    taken: (count) => `Aceptados en 90 días: ${count}`,
    look: 'Verlo',
    answers: 'Respuestas para tocar',
    answersHint:
      'Una en cada línea, hasta ocho, en el mismo orden en cada idioma. Déjalo vacío para no preguntar nada. La página también deja escribir unas palabras. No preguntes por la salud ni por la etapa de la vida.',
    answered: 'Respuestas en 90 días',
    answersOf: 'Respuestas a correos',
    gift: 'Lo que reciben gratis',
    giftHint:
      'Una visita o un paquete tuyo, también uno que no está a la venta. Solo vale para las clases que cubre. Cada cliente puede aceptarlo durante 30 días después del correo.',
    noGift: 'Elige uno',
    needsGift: 'Le falta lo que regala. Cámbialo para elegir una visita o un paquete.',
    gives: (name) => `Regala: ${name}.`,
    moreDays: 'Días de más que pueden tomar por su cuenta',
    moreDaysHint:
      'Con un toque, una vez por pase. Déjalo vacío para no ofrecer ninguno. Máximo 90.',
    givesDays: (days) =>
      `Pueden hacer que su pase dure ${days} ${days === 1 ? 'día' : 'días'} más, una vez.`,
    turnOn: 'Encenderlo',
    turnOff: 'Apagarlo',
    onNow: 'Se envía solo a partir de mañana, hasta que alguien lo apague.',
    offNow: 'No sale ninguno más, tampoco los que esperan. Conserva sus textos.',
    offAfter:
      'Está encendido. Después de un cambio queda apagado, hasta que alguien que puede aprobar lo encienda de nuevo.',
    needsYes: 'Solo les llega a clientes que aceptaron novedades y ofertas por correo.',
    needsNoNo: 'Les llega a todos los clientes que no dijeron que no a las novedades por correo.',
    reach: (people, emails) =>
      `En los últimos 30 días habría sido para unos ${people} clientes. De ellos lo habrían recibido: unos ${emails}.`,
    link: 'Enlace a donde se escriben las reseñas',
    linkHint: 'Empieza con https://. Pídeselo a todos de la misma manera y no des nada a cambio.',
    needsLink: 'Le falta el enlace a donde se escriben las reseñas. Cámbialo para ponerlo.',
    button: 'Texto antes del enlace',
    passHint:
      'Escribe {name} para el nombre, {left} para lo que queda en el pase y {last_day} para su último día.',
    ends: 'Al final van el enlace, el nombre y la dirección del estudio, y cómo dejar de recibir estos correos.',
    pauseTitle: 'No recibir más correos como este',
    pauseMean:
      'Dejamos de escribirte cuando no vienes por un tiempo. No hace falta que digas por qué. Las novedades y ofertas siguen llegando.',
    pauseIt: 'No quiero más correos como este',
    paused: 'Listo. No volveremos a escribirte por eso.',
    isPaused: 'No recibes correos cuando no vienes por un tiempo.',
    unpause: 'Recibirlos de nuevo',
  },
);
