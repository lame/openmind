import type { Schemas } from '../../api/client.ts';
import { both } from '../both.ts';

type Part = Schemas['FirstStep']['part'];
interface About {
  readonly name: string;
  readonly why: string;
}

const PARTS_EN: Readonly<Record<Part, About>> = {
  address: { name: 'Address', why: 'Where people come to. It stands in emails and on your pages.' },
  rooms: { name: 'Rooms', why: 'Two classes never get the same room at the same time.' },
  services: {
    name: 'What you offer',
    why: 'Each kind of class, course or private session, such as "Gentle yoga". When it is held comes later.',
  },
  team: {
    name: 'Team',
    why: 'Whoever teaches, works at the desk or helps to run the business, and what each of them may do.',
  },
  prices: {
    name: 'Prices',
    why: 'Single visits, packs of visits, memberships and whatever else you sell.',
  },
  private_sessions: {
    name: 'Private sessions',
    why: 'How long they take, where they are held, with whom and for how much.',
  },
  timetable: {
    name: 'Timetable',
    why: 'The classes of each week. One that repeats is planned once.',
  },
  rules: {
    name: 'Booking rules',
    why: 'How early people can book, and what happens when they cancel late. The usual rules are on already.',
  },
  forms: { name: 'Forms and waivers', why: 'What new clients are asked, or have to agree to.' },
  cards: {
    name: 'Payments by card',
    why: 'Connects your account at Stripe, so that people can pay online.',
  },
  look: { name: 'Your color', why: 'Your pages and emails are in it.' },
  clients: {
    name: 'Your clients',
    why: 'Bring them over from the system you have now, or add them one by one. They can also come by themselves later.',
  },
  opening: { name: 'Start to take bookings', why: 'The last step. Look at the rest first.' },
};

const PARTS_ES: Readonly<Record<Part, About>> = {
  address: {
    name: 'Dirección',
    why: 'A dónde llega la gente. Sale en los correos y en tus páginas.',
  },
  rooms: { name: 'Salones', why: 'Dos clases nunca reciben el mismo salón a la misma hora.' },
  services: {
    name: 'Lo que ofreces',
    why: 'Cada tipo de clase, curso o sesión privada, como "Yoga suave". Cuándo se da viene después.',
  },
  team: {
    name: 'Equipo',
    why: 'Quien da clases, atiende la recepción o ayuda a llevar el negocio, y qué puede hacer cada persona.',
  },
  prices: {
    name: 'Precios',
    why: 'Visitas sueltas, paquetes de visitas, membresías y lo demás que vendes.',
  },
  private_sessions: {
    name: 'Sesiones privadas',
    why: 'Cuánto duran, dónde se dan, con quién y por cuánto.',
  },
  timetable: {
    name: 'Horario',
    why: 'Las clases de cada semana. Una que se repite se planifica una sola vez.',
  },
  rules: {
    name: 'Reglas de reserva',
    why: 'Con cuánta anticipación se puede reservar y qué pasa al cancelar tarde. Las reglas usuales ya están puestas.',
  },
  forms: {
    name: 'Formularios',
    why: 'Lo que se pregunta a los clientes nuevos, o lo que tienen que aceptar.',
  },
  cards: {
    name: 'Pagos con tarjeta',
    why: 'Conecta tu cuenta de Stripe, para que la gente pueda pagar en línea.',
  },
  look: { name: 'Tu color', why: 'Tus páginas y correos lo llevan.' },
  clients: {
    name: 'Tus clientes',
    why: 'Tráelos del sistema que tienes ahora, o agrégalos uno por uno. También pueden llegar por sí mismos después.',
  },
  opening: { name: 'Empezar a recibir reservas', why: 'El último paso. Mira antes lo demás.' },
};

export const start = both(
  {
    title: 'Set up your studio',
    why: 'One part at a time. Each is saved when it is done, so you can stop at any point and go on later, also on another device.',
    parts: PARTS_EN,
    list: 'All parts',
    standings: { open: 'To do', done: 'Done', left_out: 'Not needed' },
    done: (done: number, all: number) => `${done} of ${all} parts are done.`,
    allDone: 'Everything is set up.',
    waitsFor: (part: string) => `First comes: ${part}`,
    goThere: (part: string) => `Open: ${part}`,
    leaveOut: 'We do not need this',
    takeUp: 'We need this after all',
    next: (part: string) => `Next: ${part}`,
    goOn: 'Go on with the set-up',
    started: 'Started and not finished',
    begun: {
      product: 'Something new to sell',
      private_session: 'A kind of private session',
      course: 'A course',
      webinar: 'A webinar',
      flag_test: 'A test',
    },
    keptAt: (when: string) => `Kept last on ${when}`,
    throwAway: 'Throw away',
  },
  {
    title: 'Configura tu estudio',
    why: 'Una parte a la vez. Cada una se guarda cuando está lista, así que puedes parar en cualquier momento y seguir después, también en otro dispositivo.',
    parts: PARTS_ES,
    list: 'Todas las partes',
    standings: { open: 'Por hacer', done: 'Listo', left_out: 'No hace falta' },
    done: (done: number, all: number) => `${done} de ${all} partes están listas.`,
    allDone: 'Todo está configurado.',
    waitsFor: (part: string) => `Antes viene: ${part}`,
    goThere: (part: string) => `Abrir: ${part}`,
    leaveOut: 'No nos hace falta',
    takeUp: 'Sí nos hace falta',
    next: (part: string) => `Sigue: ${part}`,
    goOn: 'Seguir con la configuración',
    started: 'Empezado y sin terminar',
    begun: {
      product: 'Algo nuevo para vender',
      private_session: 'Un tipo de sesión privada',
      course: 'Un curso',
      webinar: 'Un seminario en línea',
      flag_test: 'Una prueba',
    },
    keptAt: (when: string) => `Guardado por última vez el ${when}`,
    throwAway: 'Descartar',
  },
);
