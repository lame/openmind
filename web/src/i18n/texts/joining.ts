import type { Schemas } from '../../api/client.ts';
import { both } from '../both.ts';

type Obstacles = Readonly<Record<Schemas['Obstacle'], string>>;

const english: Obstacles = {
  works_here:
    'The record that would go belongs to someone who works or worked here. Keep that one instead.',
  family:
    'One of them looks after the other, so they are two people. End that first if it is wrong.',
  both_sign_in:
    'Both can sign in. Ask them which email they use, and take the sign-in away from the other record.',
  same_membership: 'Both have the same membership. End one of the two first.',
  payment_under_way:
    'A payment, a refund or a new card is not finished yet. Try again in 15 minutes.',
  both_have_cards: 'Both have a saved card. Remove one of the two first.',
  same_session: 'Both have a place in the same class or session. Cancel one of the two first.',
  same_course: 'Both are in the same course. Take one of the two out first.',
  same_request: 'Both wait for an answer to the same request. Answer one of the two first.',
  kept_out:
    'One of them is kept out, and the other works here. Let the one in again first, or keep them apart.',
};
const spanish: Obstacles = {
  works_here:
    'La ficha que desaparecería es de alguien que trabaja o trabajó aquí. Mejor conserva esa.',
  family:
    'Una de las dos personas cuida a la otra, así que son dos. Si es un error, quita eso primero.',
  both_sign_in:
    'Las dos pueden iniciar sesión. Pregúntale qué correo usa y quita el acceso de la otra ficha.',
  same_membership: 'Las dos tienen la misma membresía. Termina una primero.',
  payment_under_way:
    'Un pago, un reembolso o una tarjeta nueva no ha terminado. Prueba otra vez en 15 minutos.',
  both_have_cards: 'Las dos tienen una tarjeta guardada. Quita una primero.',
  same_session: 'Las dos tienen lugar en la misma clase o sesión. Cancela una primero.',
  same_course: 'Las dos están en el mismo curso. Saca una primero.',
  same_request: 'Las dos esperan respuesta a la misma solicitud. Responde una primero.',
  kept_out:
    'Una de las dos no puede entrar, y la otra trabaja aquí. Primero déjala entrar de nuevo, o no las unas.',
};

export const joining = both(
  {
    title: 'Two records of one person',
    why: 'When someone came in twice, join their two records. Bookings, passes, purchases, forms and notes of both are then in one place.',
    begin: 'Join with another record',
    find: 'Name, email or phone of the other record',
    itself: 'That is this same record. Pick the other one.',
    compare: 'Compare',
    compareSaid: (one: string, two: string) => `Compare ${one} and ${two}`,
    stays: 'Stays',
    goes: 'Goes into it',
    what: 'What they have',
    name: 'Name',
    born: 'Date of birth',
    contacts: 'Email and phone',
    since: 'Here since',
    signsIn: 'Can sign in',
    coming: 'Booked and still to come',
    visits: 'Visits so far',
    passes: 'Passes',
    memberships: 'Memberships',
    yes: 'Yes',
    no: 'No',
    swap: 'Keep the other one instead',
    inTheWay: 'They cannot be joined yet',
    forGood: 'This cannot be undone. The name of the one that stays is kept.',
    join: 'Join them for good',
    doubles: 'Possible doubles',
    doublesWhy:
      'These records share an email or phone number and a first name, or have the same full name.',
    noDoubles: 'No two records look like the same person.',
    alike: { address: 'Same email or phone', name: 'Same name' },
    apart: 'Different people',
    apartSaid: (one: string, two: string) => `${one} and ${two} are different people`,
    obstacles: english,
  },
  {
    title: 'Dos fichas de una persona',
    why: 'Si alguien está dos veces, une sus dos fichas. Las reservas, los pases, las compras, los formularios y las notas de ambas quedan en un solo lugar.',
    begin: 'Unir con otra ficha',
    find: 'Nombre, correo o teléfono de la otra ficha',
    itself: 'Es esta misma ficha. Elige la otra.',
    compare: 'Comparar',
    compareSaid: (one, two) => `Comparar a ${one} y ${two}`,
    stays: 'Se queda',
    goes: 'Pasa a la otra',
    what: 'Lo que tienen',
    name: 'Nombre',
    born: 'Fecha de nacimiento',
    contacts: 'Correo y teléfono',
    since: 'Aquí desde',
    signsIn: 'Puede iniciar sesión',
    coming: 'Reservas que vienen',
    visits: 'Visitas hasta hoy',
    passes: 'Pases',
    memberships: 'Membresías',
    yes: 'Sí',
    no: 'No',
    swap: 'Mejor conservar la otra',
    inTheWay: 'Todavía no se pueden unir',
    forGood: 'Esto no se puede deshacer. Se conserva el nombre de la ficha que se queda.',
    join: 'Unirlas para siempre',
    doubles: 'Posibles duplicados',
    doublesWhy:
      'Estas fichas comparten un correo o teléfono y el nombre, o tienen el mismo nombre completo.',
    noDoubles: 'No hay dos fichas que parezcan de la misma persona.',
    alike: { address: 'Mismo correo o teléfono', name: 'Mismo nombre' },
    apart: 'Son distintas personas',
    apartSaid: (one, two) => `${one} y ${two} son distintas personas`,
    obstacles: spanish,
  },
);
