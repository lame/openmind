import type { Schemas } from '../../api/client.ts';
import { both } from '../both.ts';

type Unsettled = Schemas['Unsettled'];
type MentionIn = Schemas['MentionIn'];

/** The words of one erasing dialog. */
interface DialogTexts {
  first: string;
  goesTitle: string;
  goes: string;
  goesServices: string;
  staysTitle: string;
  stays: string;
  knowsTitle: string;
  knows: readonly string[];
  mentions?: string;
  noUndo: string;
  typeName: (name: string) => string;
  erase: string;
}

interface ErasingTexts {
  title: string;
  why: string;
  unsettled: Readonly<Record<Unsettled, string>>;
  unsettledMine: Readonly<Record<Unsettled, string>>;
  staff: DialogTexts;
  mine: DialogTexts;
  mentions: Readonly<Record<MentionIn, string>>;
  deleted: string;
  none: string;
  stillAt: (services: string) => string;
  services: Readonly<Record<string, string>>;
  triesAgain: string;
  notKept: string;
  ownTitle: string;
  download: string;
  downloadNote: string;
  saved: string;
  deleteMine: string;
}

const staffUnsettled: Readonly<Record<Unsettled, string>> = {
  works_here:
    'They work or worked here, so their record stays. What staff did stays under their name.',
  membership: 'A membership is still running, as the member or the payer. End it first.',
  coming:
    'They have a place, a wait or a hold in a class, session or course that is not over. Cancel it first.',
  standing_time: 'They have a standing time that has not ended. End it first.',
  request: 'They have an open appointment request. Answer or close it first.',
  unpaid:
    'An order still waits for payment, a fee is due, or a bank took a payment back. Settle it first.',
  payment_under_way:
    'A payment, a refund or saving a card is not finished. Try again in a little while.',
  pass: 'They have an active or paused pass. End it first.',
  credit: 'They still have credit at a studio. Use it up or remove it first.',
  only_guardian: 'They look after someone who has no other guardian. Add another guardian first.',
  import: 'An import still has work to do, or a file is not read yet. Wait until it is done.',
};

const mineUnsettled: Readonly<Record<Unsettled, string>> = {
  works_here:
    'You work or worked here, so your record stays. Ask the studio if you have questions.',
  membership: 'Ask the studio to end your membership first.',
  coming: 'Cancel what you have booked first, or ask the studio to do it.',
  standing_time: 'Ask the studio to end your standing time first.',
  request: 'Ask the studio to close your request first.',
  unpaid: 'Ask the studio to settle or cancel what is still open first.',
  payment_under_way: 'A payment or a refund is still going through. Try again in a little while.',
  pass: 'Ask the studio to end your pass first.',
  credit: 'Ask the studio to clear your remaining credit first.',
  only_guardian:
    'Someone you look after has no other guardian. Ask the studio to add another guardian first.',
  import: 'Ask the studio to wait for its import to finish first.',
};

const mentionsEn: Readonly<Record<MentionIn, string>> = {
  task: 'Task',
  note: 'Note about someone else',
  pay: 'Extra pay or why it is held',
  expense: 'Payee or note of an expense',
};

const staffUnsettledEs: Readonly<Record<Unsettled, string>> = {
  works_here:
    'Trabaja o trabajó aquí, así que su ficha se queda. Lo que hizo el personal queda bajo su nombre.',
  membership: 'Una membresía sigue activa, como miembro o como pagador. Termínala primero.',
  coming:
    'Tiene un lugar, una espera o una reserva en una clase, sesión o curso que no ha terminado. Cancélalo primero.',
  standing_time: 'Tiene un horario fijo que no ha terminado. Termínalo primero.',
  request: 'Tiene una solicitud abierta. Respóndela o ciérrala primero.',
  unpaid:
    'Un pedido todavía espera pago, hay una cuota pendiente o un banco retiró un pago. Resuélvelo primero.',
  payment_under_way:
    'Un pago, un reembolso o guardar una tarjeta no ha terminado. Prueba de nuevo en un rato.',
  pass: 'Tiene un pase activo o en pausa. Termínalo primero.',
  credit: 'Todavía tiene saldo a favor en un estudio. Úsalo o quítalo primero.',
  only_guardian: 'Cuida a alguien que no tiene otro tutor. Agrega otro tutor primero.',
  import:
    'Una importación todavía tiene trabajo pendiente, o un archivo no se ha leído. Espera a que termine.',
};

const mineUnsettledEs: Readonly<Record<Unsettled, string>> = {
  works_here:
    'Trabajas o trabajaste aquí, así que tu ficha se queda. Pregúntale al estudio si tienes dudas.',
  membership: 'Pídele al estudio que termine tu membresía primero.',
  coming: 'Cancela primero lo que tienes reservado, o pídele al estudio que lo haga.',
  standing_time: 'Pídele al estudio que termine tu horario fijo primero.',
  request: 'Pídele al estudio que cierre tu solicitud primero.',
  unpaid: 'Pídele al estudio que salde o cancele lo que sigue pendiente primero.',
  payment_under_way: 'Un pago o un reembolso sigue en curso. Inténtalo de nuevo en un rato.',
  pass: 'Pídele al estudio que termine tu pase primero.',
  credit: 'Pídele al estudio que quite tu saldo pendiente primero.',
  only_guardian:
    'Alguien a quien cuidas no tiene otro tutor. Pídele al estudio que agregue otro tutor primero.',
  import: 'Pídele al estudio que espere a que termine su importación primero.',
};

const mentionsEs: Readonly<Record<MentionIn, string>> = {
  task: 'Tarea',
  note: 'Nota sobre otra persona',
  pay: 'Pago extra o motivo de retención',
  expense: 'Beneficiario o nota de un gasto',
};

export const erasing = both<ErasingTexts>(
  {
    title: "Delete this client's data",
    why: 'Use this when the client has asked for their data to be deleted. To hide them without deleting anything, archive them instead.',
    unsettled: staffUnsettled,
    unsettledMine: mineUnsettled,
    staff: {
      first: 'First:',
      goesTitle: 'What goes',
      goes: 'Name, email, phone, date of birth, notes, forms, files, consents and sign-in.',
      goesServices: 'What Stripe, Mailchimp and Twilio keep of them, if they are connected.',
      staysTitle: 'What stays without their name',
      stays:
        'Orders, payments, visits and the books, because the law asks a business to keep its accounts.',
      knowsTitle: 'What to know',
      knows: [
        'Signed waivers are deleted too. Print them first if you must keep them.',
        'Older backups still have the data until they expire: 30 days, and the first backup of each month for a year. After a restore, this client is deleted again.',
        'If each change is also copied to another company, the sealed files there have the data for about 15 more weeks, and after a restore for up to 20. Then they are deleted there by themselves.',
        'What an old booking system, an email program or a phone keeps must be deleted there.',
        'If they come back, add them as someone new.',
      ],
      mentions: 'Their name also stands here. Change these by hand first:',
      noUndo: 'This cannot be undone.',
      typeName: (name) => `Type ${name} to confirm`,
      erase: 'Delete for good',
    },
    mine: {
      first: 'First:',
      goesTitle: 'What goes',
      goes: 'Your name, email, phone, date of birth, notes, forms, files, consents and sign-in.',
      goesServices: 'What Stripe, Mailchimp and Twilio keep of you, if the studio uses them.',
      staysTitle: 'What stays without your name',
      stays:
        'Orders, payments, visits and the books, because the law asks a business to keep its accounts.',
      knowsTitle: 'What to know',
      knows: [
        'Signed waivers are deleted too. Download the ones you need first.',
        'Older backups still have your data until they expire: 30 days, and the first backup of each month for a year. After a restore, you are deleted again.',
        'If the studio also copies each change to another company, the sealed files there have your data for about 15 more weeks, and after a restore for up to 20. Then they are deleted there by themselves.',
        'What an old booking system, an email program or a phone keeps must be deleted there.',
        'If you come back, you will be added as a new client.',
      ],
      noUndo: 'This cannot be undone.',
      typeName: (name) => `Type ${name} to confirm`,
      erase: 'Delete for good',
    },
    mentions: mentionsEn,
    deleted: 'Deleted clients',
    none: 'No client has been deleted yet.',
    stillAt: (services) => `Still to be deleted at: ${services}.`,
    services: {
      files: 'stored files',
      stripe: 'Stripe',
      mailchimp: 'Mailchimp',
      twilio: 'Twilio',
      reports: 'the copy for reports',
      ledger: 'the changes that wait for the copy with another company',
    },
    triesAgain: 'It is tried again each day. Check that the service is connected.',
    notKept: 'Not yet noted beside the backups.',
    ownTitle: 'Your data',
    download: 'Download my data',
    downloadNote:
      'It has your last visits and your last 50 orders. For everything, ask the studio. You save your photo further up. Scans of forms that you signed on paper are not in it: open each under your forms and save it.',
    saved: 'Saved.',
    deleteMine: 'Delete my data',
  },
  {
    title: 'Borrar los datos de este cliente',
    why: 'Úsalo cuando el cliente pida que se borren sus datos. Para solo ocultarlo, archívalo en su lugar.',
    unsettled: staffUnsettledEs,
    unsettledMine: mineUnsettledEs,
    staff: {
      first: 'Primero:',
      goesTitle: 'Lo que se borra',
      goes: 'Nombre, correo, teléfono, fecha de nacimiento, notas, formularios, archivos, consentimientos y acceso.',
      goesServices:
        'Lo que Stripe, Mailchimp y Twilio guardan de esta persona, si están conectados.',
      staysTitle: 'Lo que queda sin su nombre',
      stays:
        'Los pedidos, los pagos, las visitas y los libros, porque la ley pide que un negocio conserve sus cuentas.',
      knowsTitle: 'Lo que debes saber',
      knows: [
        'También se borran los descargos firmados. Imprímelos antes si tienes que conservarlos.',
        'Las copias de seguridad antiguas todavía tienen los datos hasta que caduquen: 30 días, y la primera copia de cada mes durante un año. Después de una restauración, el cliente se borra otra vez.',
        'Si cada cambio también se copia a otra empresa, los archivos sellados de allí tienen los datos unas 15 semanas más, y después de una restauración hasta 20. Luego se borran allí solos.',
        'Lo que guarda un sistema de reservas antiguo, un programa de correo o un teléfono se debe borrar allí.',
        'Si vuelve, agrégalo como una persona nueva.',
      ],
      mentions: 'Su nombre también aparece aquí. Cámbialos a mano primero:',
      noUndo: 'Esto no se puede deshacer.',
      typeName: (name) => `Escribe ${name} para confirmar`,
      erase: 'Borrar definitivamente',
    },
    mine: {
      first: 'Primero:',
      goesTitle: 'Lo que se borra',
      goes: 'Tu nombre, correo, teléfono, fecha de nacimiento, notas, formularios, archivos, consentimientos y acceso.',
      goesServices: 'Lo que Stripe, Mailchimp y Twilio guardan de ti, si el estudio los usa.',
      staysTitle: 'Lo que queda sin tu nombre',
      stays:
        'Los pedidos, los pagos, las visitas y los libros, porque la ley pide que un negocio conserve sus cuentas.',
      knowsTitle: 'Lo que debes saber',
      knows: [
        'También se borran los descargos firmados. Descarga antes los que necesites.',
        'Las copias de seguridad antiguas todavía tienen tus datos hasta que caduquen: 30 días, y la primera copia de cada mes durante un año. Después de una restauración, se te borra otra vez.',
        'Si el estudio también copia cada cambio a otra empresa, los archivos sellados de allí tienen tus datos unas 15 semanas más, y después de una restauración hasta 20. Luego se borran allí solos.',
        'Lo que guarda un sistema de reservas antiguo, un programa de correo o un teléfono se debe borrar allí.',
        'Si vuelves, te agregarán como cliente nuevo.',
      ],
      noUndo: 'Esto no se puede deshacer.',
      typeName: (name) => `Escribe ${name} para confirmar`,
      erase: 'Borrar definitivamente',
    },
    mentions: mentionsEs,
    deleted: 'Clientes borrados',
    none: 'Todavía no se ha borrado ningún cliente.',
    stillAt: (services) => `Todavía se debe borrar en: ${services}.`,
    services: {
      files: 'archivos guardados',
      stripe: 'Stripe',
      mailchimp: 'Mailchimp',
      twilio: 'Twilio',
      reports: 'la copia para los informes',
      ledger: 'los cambios que esperan a la copia en otra empresa',
    },
    triesAgain: 'Se intenta cada día. Revisa que el servicio esté conectado.',
    notKept: 'Todavía no se anotó junto a las copias de seguridad.',
    ownTitle: 'Tus datos',
    download: 'Descargar mis datos',
    downloadNote:
      'Tiene tus últimas visitas y tus últimos 50 pedidos. Para todo lo demás, pregúntale al estudio. Tu foto la guardas más arriba. No trae los escaneos de los formularios que firmaste en papel: abre cada uno en tus formularios y guárdalo.',
    saved: 'Guardado.',
    deleteMine: 'Borrar mis datos',
  },
);
