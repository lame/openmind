import { both } from '../both.ts';

export const practice = both(
  {
    title: 'Practice',
    why: 'While the old system still runs the studio, our rules answer each new booking, cancellation and bill of it too. Nobody is told anything, and nobody is charged. Here you see what would have gone differently.',
    none: 'Nothing was practised yet. It begins with the second reading, for bookings and cancellations that come with the time at which the client made them, and for bills.',
    heads: {
      line: 'What',
      asked: 'Practised',
      differ: 'Different',
      open: 'Not explained',
      since: 'Since',
      last: 'Last one not explained',
    },
    never: 'none',
    lines: {
      workshops: 'Workshops and courses',
      private_sessions: 'Private sessions',
      classes: 'Classes',
    },
    differences: 'What would have gone differently',
    questions: { booking: 'booked', cancel: 'cancelled', bill: 'membership bill' },
    forClass: (name: string, when: string) => `${name}, ${when}`,
    theirs: 'Old system',
    ours: 'Here',
    bookedWith: (pass: string) => `has a place, paid with ${pass}`,
    lastDay: (pass: string, day: string) => `${pass} (until ${day})`,
    bookedWithout: 'has a place, and no pass is known to pay for it',
    waits: 'waits in line',
    cancelledInTime: 'cancelled in time',
    cancelledLate: 'cancelled late',
    cannotCancel: 'cannot cancel any more',
    nextBill: (amount: string, day: string) => `next bill of ${amount} on ${day}`,
    refused: {
      not_open_yet: 'cannot book yet',
      closed: 'cannot book any more',
      full: 'is refused, because it is full',
      booked_elsewhere: 'is refused, because they have something else at that time',
      no_pass: 'is refused, because no pass fits',
      not_held_that_way: 'is refused, because nobody can take part that way',
      gone: 'is refused, because the class or the client is not there any more',
    },
    explain: 'Say why it is fine',
    change: 'Change the note',
    explainWhy:
      'Such as: the front desk booked it. Then it no longer counts as open. If it is not fine, change your rules here before you change over. What was answered before stays as it was, so note that you changed them.',
    note: 'Why it is fine',
    noteHint: 'Leave it empty to count it as open again.',
    save: 'Save the note',
    more: 'Older ones',
    answers: {
      title: 'What your website was told',
      why: "The website's server can pass on what the old system answered, such as the places left in a class or a client's bookings. We compare it with what we would have said, and tell the website nothing.",
      makeKey: 'Make a key',
      address: 'Give it this address',
      copyAddress: 'Copy the address',
      copyKey: 'Copy the key',
      keyOnce: 'Copy the key now. It is shown only this once.',
      keyHow:
        'It belongs among the secrets of the server, never in a page. The server sends it in Openmind-Answer-Key, to the address above.',
      lastAnswer: (when: string) => `Last answer: ${when}`,
      noAnswer: 'No answer came yet.',
      noticesFirst:
        'Set up the notices of the old system above first. Without them, a booking made since the last daily reading shows as a difference.',
      classesCompared: (compared: number, differ: number) =>
        `${compared} ${compared === 1 ? 'class' : 'classes'} compared, ${differ} ${
          differ === 1 ? 'differs' : 'differ'
        } now.`,
      clientsCompared: (compared: number, differ: number) =>
        `${compared} ${compared === 1 ? 'client' : 'clients'} compared, ${differ} ${
          differ === 1 ? 'differs' : 'differ'
        } now.`,
      skipped: (count: number) =>
        count === 1
          ? 'One answer was not compared because something was still to be read.'
          : `${count} answers were not compared because something was still to be read.`,
      unknown: (count: number) =>
        count === 1
          ? 'One answer named a class or client that we do not know.'
          : `${count} answers named a class or client that we do not know.`,
      since: (when: string) => `since ${when}`,
      placesLeft: (places: number) => (places === 1 ? '1 place left' : `${places} places left`),
      classNumber: (id: string) => `Class ${id}`,
      passLeft: (id: string, visits: number) =>
        `Pass ${id}: ${visits} ${visits === 1 ? 'visit' : 'visits'} left`,
      passWithoutLimit: (id: string) => `Pass ${id}: without a limit`,
      nothing: 'nothing',
      makeNew: 'Make a new key',
      makeNewWhy: 'A new key replaces the old one. The old one stops at once.',
      endKey: 'End the key',
      endKeyWhy:
        'The website may no longer pass on what the old system answered. Answers that came stay.',
    },
  },
  {
    title: 'Práctica',
    why: 'Mientras el sistema anterior todavía lleva el estudio, nuestras reglas también responden a cada reserva, cancelación y cobro nuevo. A nadie se le avisa ni se le cobra. Aquí ves qué habría sido distinto.',
    none: 'Todavía no se practicó nada. Empieza con la segunda lectura, para las reservas y cancelaciones que traen la hora en que las hizo el cliente, y para los cobros.',
    heads: {
      line: 'Qué',
      asked: 'Practicado',
      differ: 'Distinto',
      open: 'Sin explicar',
      since: 'Desde',
      last: 'Lo último sin explicar',
    },
    never: 'nada',
    lines: {
      workshops: 'Talleres y cursos',
      private_sessions: 'Sesiones privadas',
      classes: 'Clases',
    },
    differences: 'Qué habría sido distinto',
    questions: { booking: 'reservó', cancel: 'canceló', bill: 'cobro de la membresía' },
    forClass: (name, when) => `${name}, ${when}`,
    theirs: 'Sistema anterior',
    ours: 'Aquí',
    bookedWith: (pass) => `tiene lugar, pagado con ${pass}`,
    lastDay: (pass, day) => `${pass} (hasta el ${day})`,
    bookedWithout: 'tiene lugar, y no se conoce un pase que lo pague',
    waits: 'espera en la lista',
    cancelledInTime: 'canceló a tiempo',
    cancelledLate: 'canceló tarde',
    cannotCancel: 'ya no puede cancelar',
    nextBill: (amount, day) => `próximo cobro de ${amount} el ${day}`,
    refused: {
      not_open_yet: 'todavía no puede reservar',
      closed: 'ya no puede reservar',
      full: 'no puede, porque está lleno',
      booked_elsewhere: 'no puede, porque tiene otra cosa a esa hora',
      no_pass: 'no puede, porque ningún pase sirve',
      not_held_that_way: 'no puede, porque así no se puede participar',
      gone: 'no puede, porque la clase o el cliente ya no está',
    },
    explain: 'Decir por qué está bien',
    change: 'Cambiar la nota',
    explainWhy:
      'Por ejemplo: lo reservó la recepción. Entonces ya no cuenta como pendiente. Si no está bien, cambia aquí tus reglas antes de hacer el cambio. Lo que ya se respondió queda igual, así que anota que las cambiaste.',
    note: 'Por qué está bien',
    noteHint: 'Déjalo vacío para que vuelva a contar como pendiente.',
    save: 'Guardar la nota',
    more: 'Más antiguas',
    answers: {
      title: 'Lo que se le dijo a tu sitio web',
      why: 'El servidor de tu sitio web puede pasar lo que respondió el sistema anterior, como los lugares que quedan en una clase o las reservas de un cliente. Lo comparamos con lo que habríamos dicho nosotros, y al sitio web no le decimos nada.',
      makeKey: 'Crear una clave',
      address: 'Dale esta dirección',
      copyAddress: 'Copiar la dirección',
      copyKey: 'Copiar la clave',
      keyOnce: 'Copia la clave ahora. Se muestra solo esta vez.',
      keyHow:
        'Va entre los secretos del servidor, nunca en una página. El servidor la envía en Openmind-Answer-Key, a la dirección de arriba.',
      lastAnswer: (when: string) => `Última respuesta: ${when}`,
      noAnswer: 'Todavía no llegó ninguna respuesta.',
      noticesFirst:
        'Configura antes los avisos del sistema anterior, más arriba. Sin ellos, una reserva hecha desde la última lectura diaria aparece como diferencia.',
      classesCompared: (compared: number, differ: number) =>
        `${compared} ${compared === 1 ? 'clase comparada' : 'clases comparadas'}, ${differ} ${
          differ === 1 ? 'difiere ahora' : 'difieren ahora'
        }.`,
      clientsCompared: (compared: number, differ: number) =>
        `${compared} ${compared === 1 ? 'cliente comparado' : 'clientes comparados'}, ${differ} ${
          differ === 1 ? 'difiere ahora' : 'difieren ahora'
        }.`,
      skipped: (count: number) =>
        count === 1
          ? 'Una respuesta no se comparó porque todavía había algo por leer.'
          : `${count} respuestas no se compararon porque todavía había algo por leer.`,
      unknown: (count: number) =>
        count === 1
          ? 'Una respuesta nombró una clase o un cliente que no conocemos.'
          : `${count} respuestas nombraron una clase o un cliente que no conocemos.`,
      since: (when: string) => `desde ${when}`,
      placesLeft: (places: number) => (places === 1 ? 'queda 1 lugar' : `quedan ${places} lugares`),
      classNumber: (id: string) => `Clase ${id}`,
      passLeft: (id: string, visits: number) =>
        `Pase ${id}: ${visits === 1 ? 'queda 1 visita' : `quedan ${visits} visitas`}`,
      passWithoutLimit: (id: string) => `Pase ${id}: sin límite`,
      nothing: 'nada',
      makeNew: 'Crear una clave nueva',
      makeNewWhy: 'Una clave nueva reemplaza a la anterior. La anterior deja de servir al momento.',
      endKey: 'Terminar la clave',
      endKeyWhy:
        'El sitio web ya no puede pasar lo que respondió el sistema anterior. Las respuestas que llegaron se quedan.',
    },
  },
);
