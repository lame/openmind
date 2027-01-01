import { both } from '../both.ts';

/** What clients read while something outside of Openmind does not work. */
export const outages = both(
  {
    code: (minutes: number) =>
      `Emails are delayed at the moment. Your code goes out by itself once they work again. If it takes longer than ${minutes} minutes, ask for a new one. If you have a password or a passkey, you can start again and use that.`,
    newCode: (minutes: number) =>
      `Emails are delayed at the moment. Your code goes out by itself once they work again. If it takes longer than ${minutes} minutes, ask for a new one.`,
    form: 'Paying by card does not work at the moment. Nothing was taken. The form opens here by itself once it works again.',
    buy: 'Paying by card does not work at the moment. You can still book with a pass you have, or pay at the studio.',
    save: 'Saving a card does not work at the moment. Please try again later. Nothing else of yours changes.',
  },
  {
    code: (minutes) =>
      `Los correos están tardando en este momento. Tu código saldrá solo cuando vuelvan a funcionar. Si tarda más de ${minutes} minutos, pide uno nuevo. Si tienes una contraseña o una llave de acceso, puedes empezar de nuevo y usarla.`,
    newCode: (minutes) =>
      `Los correos están tardando en este momento. Tu código saldrá solo cuando vuelvan a funcionar. Si tarda más de ${minutes} minutos, pide uno nuevo.`,
    form: 'El pago con tarjeta no funciona en este momento. No se cobró nada. El formulario se abrirá aquí solo cuando vuelva a funcionar.',
    buy: 'El pago con tarjeta no funciona en este momento. Puedes reservar con un pase que ya tengas, o pagar en el estudio.',
    save: 'Guardar una tarjeta no funciona en este momento. Inténtalo más tarde. Nada más cambia para ti.',
  },
);

/** The same for the staff, with what they can still do. */
export const outagesAtWork = both(
  {
    cards: (since: string) =>
      `Cards have not worked since ${since}, because Stripe has trouble. You can still take cash, a check, a pass or credit. Payments and refunds that have begun are finished by themselves, so do not start them again.`,
    emails: (since: string) =>
      `Emails have not gone out since ${since}. They wait, and go out by themselves once the service is back. A client who waits for a code can use a password or a passkey, and you can book for them.`,
    texts: (since: string) =>
      `Texts have not gone out since ${since}. Each stands beside an email with the same news.`,
  },
  {
    cards: (since) =>
      `Las tarjetas no funcionan desde ${since}, porque Stripe tiene problemas. Aún puedes aceptar efectivo, un cheque, un pase o crédito. Los pagos y reembolsos ya empezados se terminan solos, así que no los empieces de nuevo.`,
    emails: (since) =>
      `Los correos no salen desde ${since}. Esperan, y salen solos cuando el servicio vuelva. Un cliente que espera un código puede usar una contraseña o una llave de acceso, y tú puedes reservar por él.`,
    texts: (since) =>
      `Los mensajes de texto no salen desde ${since}. Cada uno va junto a un correo con las mismas noticias.`,
  },
);
