import { both } from '../both.ts';

const days = (count: number, one: string, many: string): string =>
  count === 1 ? one : `${count} ${many}`;

/** Groups of clients that an email is for. */
export const groupsPage = both(
  {
    of: 'Who is it for?',
    ofs: { studio: 'Who has booked at this studio', company: 'Every client' },
    tags: { tag_ids: 'Only with one of these tags', without_tag_ids: 'Not with any of these tags' },
    someTag: 'A tag that was removed, or that you cannot see',
    someService: 'Something no longer offered',
    more: 'More about who gets it',
    counts: {
      visited_within_days: {
        label: 'Only who came in the last days',
        hint: 'How many days. Leave it empty for no limit.',
        said: (count: number) => `came in the last ${days(count, 'day', 'days')}`,
      },
      away_for_days: {
        label: 'Only who has not come for days',
        hint: 'How many days. They came before, and have nothing booked.',
        said: (count: number) => `has not come for ${days(count, '1 day', 'days')}`,
      },
      first_visit_within_days: {
        label: 'Only who came for the first time in the last days',
        hint: 'How many days since their first visit here, to any class.',
        said: (count: number) =>
          `came for the first time in the last ${days(count, 'day', 'days')}`,
      },
      min_visits: {
        label: 'Came at least so many times',
        hint: 'In the days above, if you set them. If not, ever.',
        said: (count: number) => `came at least ${days(count, 'once', 'times')}`,
      },
      max_visits: {
        label: 'Came at most so many times',
        hint: 'Counted in the same way. 0 is for who did not come in those days, or never.',
        said: (count: number) => `came at most ${days(count, 'once', 'times')}`,
      },
      pass_ends_within_days: {
        label: 'Their last pass ends in the next days',
        hint: 'How many days. Only with visits left, and without a membership. A pass that is frozen or not used yet has no end so far.',
        said: (count: number) =>
          count === 0
            ? 'last pass ends today'
            : `last pass ends within ${days(count, '1 day', 'days')}`,
      },
      max_visits_left: {
        label: 'Has at most so many visits left',
        hint: 'On all their passes together, with at least 1 left. Without a membership.',
        said: (count: number) =>
          count === 1 ? 'has 1 visit left' : `has 1 to ${count} visits left`,
      },
    },
    holds: 'What they have now',
    holdsAny: 'Anything or nothing',
    holding: {
      membership: 'With a membership',
      pass: 'With a pass, and no membership',
      nothing: 'With no pass and no membership',
    },
    services: 'Only who came to one of these',
    servicesHint:
      'Then only visits to them count for “came in the last days” and for how many times. The other questions look at every class.',
    saidNever: (names: string, within: number | undefined) =>
      `did not come${names === '' ? '' : ` to ${names}`}${within === undefined ? '' : ` in the last ${days(within, 'day', 'days')}`}`,
    saidTags: (names: string) => `with one of these tags: ${names}`,
    saidWithout: (names: string) => `without these tags: ${names}`,
    saidServices: (names: string) => `came to ${names}`,
  },
  {
    of: '¿Para quién es?',
    ofs: { studio: 'Quienes han reservado en este estudio', company: 'Todos los clientes' },
    tags: {
      tag_ids: 'Solo con una de estas etiquetas',
      without_tag_ids: 'Sin ninguna de estas etiquetas',
    },
    someTag: 'Una etiqueta que se quitó o que no puedes ver',
    someService: 'Algo que ya no se ofrece',
    more: 'Más sobre quién lo recibe',
    counts: {
      visited_within_days: {
        label: 'Solo quienes vinieron en los últimos días',
        hint: 'Cuántos días. Déjalo vacío si no hay límite.',
        said: (count) =>
          count === 1 ? 'vinieron en el último día' : `vinieron en los últimos ${count} días`,
      },
      away_for_days: {
        label: 'Solo quienes no vienen desde hace días',
        hint: 'Cuántos días. Vinieron antes y no tienen nada reservado.',
        said: (count) => `no vienen desde hace ${days(count, '1 día', 'días')}`,
      },
      first_visit_within_days: {
        label: 'Solo quienes vinieron por primera vez en los últimos días',
        hint: 'Cuántos días desde su primera visita aquí, a cualquier clase.',
        said: (count) =>
          count === 1
            ? 'vinieron por primera vez en el último día'
            : `vinieron por primera vez en los últimos ${count} días`,
      },
      min_visits: {
        label: 'Vinieron al menos tantas veces',
        hint: 'En los días de arriba, si los pusiste. Si no, desde siempre.',
        said: (count) => `vinieron al menos ${days(count, 'una vez', 'veces')}`,
      },
      max_visits: {
        label: 'Vinieron como máximo tantas veces',
        hint: 'Se cuenta igual. 0 es para quienes no vinieron en esos días, o nunca.',
        said: (count) => `vinieron como máximo ${days(count, 'una vez', 'veces')}`,
      },
      pass_ends_within_days: {
        label: 'Su último pase termina en los próximos días',
        hint: 'Cuántos días. Solo con visitas disponibles y sin membresía. Un pase congelado o sin usar todavía no tiene fecha de fin.',
        said: (count) =>
          count === 0
            ? 'su último pase termina hoy'
            : `su último pase termina en ${days(count, '1 día', 'días')} o menos`,
      },
      max_visits_left: {
        label: 'Les quedan como máximo tantas visitas',
        hint: 'En todos sus pases juntos, con al menos 1 disponible. Sin membresía.',
        said: (count) =>
          count === 1 ? 'les queda 1 visita' : `les quedan de 1 a ${count} visitas`,
      },
    },
    holds: 'Lo que tienen ahora',
    holdsAny: 'Cualquier cosa o nada',
    holding: {
      membership: 'Con una membresía',
      pass: 'Con un pase y sin membresía',
      nothing: 'Sin pase ni membresía',
    },
    services: 'Solo quienes vinieron a una de estas clases',
    servicesHint:
      'Entonces solo cuentan esas visitas para “vinieron en los últimos días” y para cuántas veces. Las otras preguntas miran todas las clases.',
    saidNever: (names, within) => {
      const to = names === '' ? '' : ` a ${names}`;
      const since = within === 1 ? ' en el último día' : ` en los últimos ${String(within)} días`;
      return `no vinieron${to}${within === undefined ? '' : since}`;
    },
    saidTags: (names) => `con una de estas etiquetas: ${names}`,
    saidWithout: (names) => `sin estas etiquetas: ${names}`,
    saidServices: (names) => `vinieron a ${names}`,
  },
);
