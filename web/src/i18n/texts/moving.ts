import { both } from '../both.ts';

export const moving = both(
  {
    title: 'Move to another host',
    whatMoves: 'Everything goes along: clients, bookings, memberships, payments and files.',
    chargedOnce: 'Nobody is charged twice.',
    standsStill: 'The studio stands still for some minutes, an hour at most.',
    oldLeads: 'Afterwards, the old address leads to the new one.',
    warning:
      'The ticket opens everything in this studio, as much as its root secret. Give it only to whoever sets up the new place, never by email or chat. It works once and ends after 7 days.',
    makeTicket: 'Make a ticket',
    ticketTitle: 'Your ticket',
    ticketOnce: 'Copy it now. It is not shown again.',
    ticketUntil: (until: string) => `It works until ${until}.`,
    ticketHow:
      'Whoever sets up the new place pastes it there. With the installer, that is openmind-host move-in.',
    copyTicket: 'Copy the ticket',
    openState: (since: string, until: string) =>
      `A ticket waits since ${since} and works until ${until}.`,
    endTicket: 'End the ticket',
    makeNewTicket: 'Make a new ticket',
    newTicketWhy: 'The ticket before stops working.',
    takenState: (by: string, at: string) => `${by} took the ticket at ${at}.`,
    takenWarning:
      "If you don't know this address, end the move now and ask for help: whoever has the ticket also has the root secret.",
    endMove: 'End the move',
    endMoveWhy: 'The new instance can no longer take this studio. This cannot be undone.',
    stoppingState: (until: string) =>
      `The studio is being moved right now and goes on by itself at the latest at ${until}.`,
    movedState: (address: string) => `It moved to ${address}.`,
    before: 'What to see to before',
    passkeyWhy:
      'These people sign in only with a passkey, which works only at this address. They should set a password and an authenticator app first, or keep recovery codes.',
    cloudflareWhy:
      "These are set at Cloudflare and not in the app, so they don't come along. Set them again at the new place.",
    beforeSignIn:
      'Sign-in with Google and others needs the new address allowed there. So does the Turnstile widget at Cloudflare, if you use one.',
    beforeWebsites:
      'Websites that sign people in with this studio, or call it, are pointed to the new address.',
    beforeNumbers:
      'Phone numbers and webhooks with the old address go on through it until it is deleted.',
    unknownTime: 'an unknown time',
    unknownAddress: 'another address',
  },
  {
    title: 'Mudar a otro servidor',
    whatMoves: 'Todo va contigo: clientes, reservas, membresías, pagos y archivos.',
    chargedOnce: 'Nadie paga dos veces.',
    standsStill: 'El estudio se queda quieto unos minutos, una hora como mucho.',
    oldLeads: 'Después, la dirección vieja lleva a la nueva.',
    warning:
      'El ticket abre todo en este estudio, tanto como su secreto raíz. Dáselo solo a quien monta el lugar nuevo, nunca por correo ni por chat. Sirve una vez y termina a los 7 días.',
    makeTicket: 'Hacer un ticket',
    ticketTitle: 'Tu ticket',
    ticketOnce: 'Cópialo ahora. No se vuelve a mostrar.',
    ticketUntil: (until) => `Sirve hasta ${until}.`,
    ticketHow:
      'Quien monta el lugar nuevo lo pega allí. Con el instalador, es openmind-host move-in.',
    copyTicket: 'Copiar el ticket',
    openState: (since, until) => `Un ticket espera desde ${since} y sirve hasta ${until}.`,
    endTicket: 'Terminar el ticket',
    makeNewTicket: 'Hacer un ticket nuevo',
    newTicketWhy: 'El ticket anterior deja de servir.',
    takenState: (by, at) => `${by} tomó el ticket el ${at}.`,
    takenWarning:
      'Si no conoces esta dirección, termina la mudanza ahora y pide ayuda: quien tiene el ticket también tiene el secreto raíz.',
    endMove: 'Terminar la mudanza',
    endMoveWhy: 'La instancia nueva ya no puede llevarse este estudio. Esto no se puede deshacer.',
    stoppingState: (until) =>
      `El estudio se está mudando en este momento y sigue solo a más tardar el ${until}.`,
    movedState: (address) => `Se mudó a ${address}.`,
    before: 'Qué revisar antes',
    passkeyWhy:
      'Estas personas entran solo con una llave de acceso, que funciona solo en esta dirección. Antes deberían poner una contraseña y una app de autenticación, o guardar códigos de recuperación.',
    cloudflareWhy:
      'Esto está puesto en Cloudflare y no en la app, así que no se viene contigo. Vuelve a ponerlo en el lugar nuevo.',
    beforeSignIn:
      'Entrar con Google y otros necesita que la dirección nueva esté permitida allí. El widget de Turnstile en Cloudflare también, si usas uno.',
    beforeWebsites:
      'Los sitios web que hacen entrar a la gente con este estudio, o que lo llaman, se apuntan a la dirección nueva.',
    beforeNumbers:
      'Los números de teléfono y los webhooks con la dirección vieja siguen pasando por ella hasta que se borre.',
    unknownTime: 'una hora desconocida',
    unknownAddress: 'otra dirección',
  },
);
