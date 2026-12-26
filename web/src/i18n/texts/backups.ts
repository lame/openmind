import { both } from '../both.ts';

export const backups = both(
  {
    title: 'Backups',
    why: 'Everything here is copied each night, and locked so that only your studio can read it. Once a week a copy is restored in an empty place, to see that it works.',
    failing:
      'The last try failed. The next one comes by itself, so there is nothing you need to do.',
    none: 'There is no backup yet. The first one comes by itself.',
    make: 'Make one now',
    asked: 'Asked for. It shows up here as soon as it is made.',
    states: {
      copying: 'being made',
      checked: 'complete',
      failed: 'failed',
      expired: 'removed',
    },
    trials: {
      asked: 'being tried now',
      equal: (day: string) => `restored for a test on ${day}: nothing was missing`,
      different: (day: string) => `restored for a test on ${day}: something was missing`,
    },
    tryIt: 'Test it',
    lookInside: 'What is in it',
    thenAndNow: (then: number, now: number) => `${then} then, ${now} now`,
    tables: {
      people: 'People',
      studios: 'Studios',
      services: 'What you offer',
      series: 'Classes that repeat',
      sessions: 'Single classes',
      tags: 'Tags',
      role_grants: 'Roles given',
    },
  },
  {
    title: 'Copias de seguridad',
    why: 'Todo se copia cada noche, y se cierra para que solo tu estudio pueda leerlo. Una vez por semana una copia se restaura en un lugar vacío, para ver que funciona.',
    failing: 'El último intento falló. El próximo llega solo, así que no tienes que hacer nada.',
    none: 'Todavía no hay ninguna copia. La primera llega sola.',
    make: 'Hacer una ahora',
    asked: 'Pedida. Aparece aquí en cuanto esté hecha.',
    states: {
      copying: 'en camino',
      checked: 'completa',
      failed: 'falló',
      expired: 'borrada',
    },
    trials: {
      asked: 'se está probando ahora',
      equal: (day) => `restaurada como prueba el ${day}: no faltaba nada`,
      different: (day) => `restaurada como prueba el ${day}: faltaba algo`,
    },
    tryIt: 'Probarla',
    lookInside: 'Qué contiene',
    thenAndNow: (then, now) => `${then} entonces, ${now} ahora`,
    tables: {
      people: 'Personas',
      studios: 'Estudios',
      services: 'Lo que ofreces',
      series: 'Clases que se repiten',
      sessions: 'Clases sueltas',
      tags: 'Etiquetas',
      role_grants: 'Roles dados',
    },
  },
);
