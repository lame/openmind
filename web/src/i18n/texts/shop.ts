import { both } from '../both.ts';

type Every = 'weeks' | 'months' | 'years';

const EVERY = {
  en: {
    weeks: ['week', 'weeks'],
    months: ['month', 'months'],
    years: ['year', 'years'],
  },
  es: {
    weeks: ['semana', 'semanas'],
    months: ['mes', 'meses'],
    years: ['año', 'años'],
  },
} as const;

const visits = {
  en: (count: number) => (count === 1 ? '1 visit' : `${count} visits`),
  es: (count: number) => (count === 1 ? '1 visita' : `${count} visitas`),
};

const oneOrMore = ([one, more]: readonly [string, string], count: number): string =>
  count === 1 ? one : `${count} ${more}`;

export const shop = both(
  {
    title: 'Prices',
    nothing: 'There is nothing to buy here yet.',
    where: 'Studio',
    buy: 'Buy',
    buyThis: (name: string) => `Buy ${name}`,
    signIn: 'Sign in to buy',
    noCards: 'You cannot pay here by card at the moment. To buy something, please ask the studio.',
    noCardsCode: 'If you have a code that pays for it,',
    signInForCode: 'sign in to use it.',
    forNew: (price: string) => `${price} if you are new here`,
    forNewAtFirst: (price: string) => `${price} the first time if you are new here`,
    onlyNew: 'only if you are new here',
    hasIt: 'You have this already.',
    notForYou: 'You cannot buy this now. Some offers are only for people who are new here.',
    plusTax: 'plus tax',
    signUpFee: (price: string) => `${price} once, when you join`,
    stay: (months: number) =>
      months === 1 ? 'You stay for at least a month' : `You stay for at least ${months} months`,
    every: (every: Every, count: number) => `every ${oneOrMore(EVERY.en[every], count)}`,
    visits: visits.en,
    forClasses: 'For classes, not for private sessions',
    forPrivate: 'Only for private sessions',
    onlyFor: (names: string) => `Only for ${names}`,
    theseFit: 'You can use these for what you want to book.',
    showAll: 'Show all prices',
    visitsEach: (count: number) => `${visits.en(count)} each time`,
    unlimited: 'As many visits as you like',
    goodFor: (count: number, unit: 'days' | 'months') =>
      unit === 'days' ? `Good for ${count} days` : `Good for ${oneOrMore(EVERY.en.months, count)}`,
  },
  {
    title: 'Precios',
    nothing: 'Todavía no hay nada que comprar aquí.',
    where: 'Estudio',
    buy: 'Comprar',
    buyThis: (name) => `Comprar ${name}`,
    signIn: 'Entra para comprar',
    noCards: 'Por ahora no puedes pagar aquí con tarjeta. Para comprar algo, habla con el estudio.',
    noCardsCode: 'Si tienes un código que lo paga,',
    signInForCode: 'entra para usarlo.',
    forNew: (price) => `${price} si es tu primera vez aquí`,
    forNewAtFirst: (price) => `${price} el primer cobro si es tu primera vez aquí`,
    onlyNew: 'solo si es tu primera vez aquí',
    hasIt: 'Ya tienes esto.',
    notForYou:
      'No puedes comprar esto ahora. Algunas ofertas son solo para quien viene por primera vez.',
    plusTax: 'más impuestos',
    signUpFee: (price) => `${price} una sola vez, al inscribirte`,
    stay: (months) =>
      months === 1 ? 'Te quedas al menos un mes' : `Te quedas al menos ${months} meses`,
    every: (every, count) => `cada ${oneOrMore(EVERY.es[every], count)}`,
    visits: visits.es,
    forClasses: 'Para clases, no para sesiones privadas',
    forPrivate: 'Solo para sesiones privadas',
    onlyFor: (names) => `Solo para ${names}`,
    theseFit: 'Puedes usar estos para lo que quieres reservar.',
    showAll: 'Ver todos los precios',
    visitsEach: (count) => `${visits.es(count)} cada vez`,
    unlimited: 'Todas las visitas que quieras',
    goodFor: (count, unit) =>
      unit === 'days' ? `Vale ${count} días` : `Vale ${oneOrMore(EVERY.es.months, count)}`,
  },
);

export const pay = both(
  {
    title: 'Pay',
    total: 'Total',
    tax: 'Tax',
    tip: 'Tip',
    lessThan: (price: string) => `instead of ${price}`,
    taxWithin: (price: string) => `with ${price} tax in it`,
    signingUp: (name: string) => `Joining ${name}, once`,
    pay: (price: string) => `Pay ${price}`,
    atDesk: 'This is being paid at the desk now. The card reader there asks for a card.',
    preparing: 'The form is being made. It takes a few seconds.',
    noForm: 'The form of Stripe could not be shown. Check your connection.',
    declined: 'Your bank said no to the last card. You can try again, or use another one.',
    failed: 'It did not work. If anything was charged after all, this page says so in a moment.',
    working: 'Your bank is working on it. You can close this page, and we go on by ourselves.',
    closing: 'It is being called off.',
    paid: 'It is paid. Thank you!',
    free: 'It is yours, and costs nothing.',
    sentBack:
      'You paid, but what you wanted was no longer there. Your money is on its way back to you.',
    over: 'This was not paid, and is over.',
    stillOwed: 'This was not paid now, so the bill is still open. You find it in your account.',
    leave: 'Do not pay',
    toShop: 'Back to the prices',
    toAccount: 'See what you have',
    toBookings: 'My bookings',
    keptUntil: (time: string) =>
      `We keep your place until ${time}. If you pay later than that, you get a place only if one is free.`,
    keptNoMore:
      'Your place is not kept any more. If you pay now, you get a place only if one is free. What you buy is yours in any case.',
    timeKeptUntil: (time: string) =>
      `We keep this time for you until ${time}. If you pay later than that and it is no longer free, your money goes back to you.`,
    timeKeptNoMore:
      'This time is not kept for you any more. If you pay now, you get it only if it is still free. If not, your money goes back to you.',
    timeGone: 'This session is not booked any more. You can book another time.',
    placeBooked: 'Your place is booked.',
    placeWaits:
      'The class is full now, so you are the first in line. What you bought is not used until you have a place.',
    placeOffered: 'A place is free for you. Take it in your bookings before the time is over.',
    placeGone:
      'Your place is not booked. What you bought is yours, and you can book something else with it.',
    boxFor: (person: string, email: string) => `For ${person}, ${email}`,
    boxEmail: 'Your email address',
    boxEmailHint:
      'The one of the account above. The card is kept there, so we make sure that it is yours.',
    boxBank: 'Your bank wants to know that it is you.',
    boxBankAgain: 'Open the page of the bank',
    boxRobot: 'Some cards were declined. Please show that you are a person.',
    boxRobotFirst: 'Please finish the check above first.',
    boxNoRobot: 'The check can not be shown here. Try again later, or pay at the studio.',
    boxNoForm: 'The form can not be shown here.',
    boxOutside: 'Pay on a page of its own',
    boxOver: 'The time to pay is over. Nothing was charged. Go back and begin again.',
    boxDeclined: 'This card was not charged. You can try again, or use another one.',
    boxNoMore:
      'This card was not charged, and this order is over. Go back if you want to begin again.',
    boxStillOwed:
      'This card was not charged, and the bill is still open. Go back if you want to try again.',
    boxGone:
      'This can not be shown any more. Look in your account before you pay again: if you paid, it is there.',
    boxSavedCard: 'Use a card you saved',
    boxNewCard: 'Type a new card',
    boxCodeWhy: (email: string) =>
      `To use a card you saved, we first make sure that it is you. We send 8 digits to ${email}.`,
    boxSendCode: 'Send the digits',
    boxNewCode: 'Send new digits',
    boxCodeSent: (email: string, { minutes, count }: { minutes: number; count: number }) =>
      `We sent ${count > 1 ? 'new digits' : '8 digits'} to ${email}. They are good for ${minutes} minutes.${count > 1 ? ' The ones before no longer work.' : ''}`,
    boxCodeElse:
      'Without the email, go back to the website and begin again. Nothing was charged yet.',
    boxCode: 'The 8 digits from the email',
    boxCodeHint: 'Type them only here, and only if you are paying this now.',
    boxShowCards: 'Go on',
    boxWhichCard: 'Which card?',
    boxNoCards: 'There is no saved card that can pay this.',
    boxCardForAll:
      'From now on, all memberships that you pay for here are charged to this card by themselves, also a bill that failed before. You can change that in your account.',
    repeats: (price: string, often: string, from: string) =>
      `After that, ${price} ${often}, from ${from}, until you end it.`,
    keepsCard:
      'We keep this card with Stripe. From now on, all memberships that you pay for here are charged to it by themselves, also a bill that failed before. You can change that in your account.',
    saveTitle: 'Save a card',
    save: 'Save the card',
    saved: 'The card is saved.',
    notSaved:
      'Your bank said no, so the card was not saved. You can try again, or use another one.',
    notThereYet: 'The card is not there yet.',
  },
  {
    title: 'Pagar',
    total: 'Total',
    tax: 'Impuestos',
    tip: 'Propina',
    lessThan: (price) => `en vez de ${price}`,
    taxWithin: (price) => `incluye ${price} de impuestos`,
    signingUp: (name) => `Inscripción en ${name}, una sola vez`,
    pay: (price) => `Pagar ${price}`,
    atDesk: 'Esto se está pagando ahora en recepción. El lector de allí pide una tarjeta.',
    preparing: 'Estamos preparando el formulario. Tarda unos segundos.',
    noForm: 'No pudimos mostrar el formulario de Stripe. Revisa tu conexión.',
    declined: 'Tu banco rechazó la última tarjeta. Puedes intentarlo de nuevo o usar otra.',
    failed: 'No funcionó. Si de todos modos se cobró algo, esta página lo dirá en un momento.',
    working:
      'Tu banco lo está procesando. Puedes cerrar esta página, y seguimos por nuestra cuenta.',
    closing: 'Se está anulando.',
    paid: 'Está pagado. ¡Gracias!',
    free: 'Ya es tuyo, y no cuesta nada.',
    sentBack: 'Pagaste, pero lo que querías ya no estaba disponible. Tu dinero va de regreso.',
    over: 'Esto no se pagó y ya terminó.',
    stillOwed:
      'Esto no se pagó ahora, así que la cuenta sigue abierta. La encuentras en tu cuenta.',
    leave: 'No pagar',
    toShop: 'Volver a los precios',
    toAccount: 'Ver lo que tienes',
    toBookings: 'Mis reservas',
    keptUntil: (time) =>
      `Te guardamos el lugar hasta las ${time}. Si pagas más tarde, tendrás un lugar solo si queda uno libre.`,
    keptNoMore:
      'Ya no te guardamos el lugar. Si pagas ahora, tendrás un lugar solo si queda uno libre. Lo que compras es tuyo de todos modos.',
    timeKeptUntil: (time) =>
      `Te guardamos esta hora hasta las ${time}. Si pagas más tarde y ya no está libre, te devolvemos el dinero.`,
    timeKeptNoMore:
      'Ya no te guardamos esta hora. Si pagas ahora, la tendrás solo si sigue libre. Si no, te devolvemos el dinero.',
    timeGone: 'Esta sesión ya no está reservada. Puedes reservar otra hora.',
    placeBooked: 'Tu lugar está reservado.',
    placeWaits:
      'La clase está llena ahora, así que eres el primer turno en la lista de espera. Lo que compraste no se usa hasta que tengas un lugar.',
    placeOffered: 'Hay un lugar para ti. Tómalo en tus reservas antes de que se acabe el tiempo.',
    placeGone:
      'Tu lugar no está reservado. Lo que compraste es tuyo, y puedes reservar otra cosa con eso.',
    boxFor: (person, email) => `Para ${person}, ${email}`,
    boxEmail: 'Tu correo electrónico',
    boxEmailHint: 'El de la cuenta de arriba. La tarjeta se guarda ahí, y así sabemos que es tuya.',
    boxBank: 'Tu banco quiere confirmar que eres tú.',
    boxBankAgain: 'Abrir la página del banco',
    boxRobot: 'Algunas tarjetas fueron rechazadas. Demuestra que eres una persona.',
    boxRobotFirst: 'Primero termina la comprobación de arriba.',
    boxNoRobot:
      'La comprobación no se puede mostrar aquí. Inténtalo más tarde o paga en el estudio.',
    boxNoForm: 'El formulario no se puede mostrar aquí.',
    boxOutside: 'Pagar en una página aparte',
    boxOver: 'Se acabó el tiempo para pagar. No se cobró nada. Vuelve atrás y empieza de nuevo.',
    boxDeclined: 'No se cobró nada a esta tarjeta. Puedes intentarlo de nuevo o usar otra.',
    boxNoMore:
      'No se cobró nada a esta tarjeta, y este pedido terminó. Vuelve atrás si quieres empezar de nuevo.',
    boxStillOwed:
      'No se cobró nada a esta tarjeta, y la cuenta sigue abierta. Vuelve atrás si quieres intentarlo de nuevo.',
    boxGone:
      'Esto ya no se puede mostrar. Mira en tu cuenta antes de pagar otra vez: si pagaste, está ahí.',
    boxSavedCard: 'Usar una tarjeta guardada',
    boxNewCard: 'Escribir otra tarjeta',
    boxCodeWhy: (email) =>
      `Para usar una tarjeta guardada, primero confirmamos que eres tú. Enviamos 8 dígitos a ${email}.`,
    boxSendCode: 'Enviar los dígitos',
    boxNewCode: 'Enviar otros dígitos',
    boxCodeSent: (email, { minutes, count }) =>
      `Enviamos ${count > 1 ? 'otros dígitos' : '8 dígitos'} a ${email}. Funcionan durante ${minutes} minutos.${count > 1 ? ' Los de antes ya no sirven.' : ''}`,
    boxCodeElse: 'Sin el correo, vuelve al sitio web y empieza de nuevo. Todavía no se cobró nada.',
    boxCode: 'Los 8 dígitos del correo',
    boxCodeHint: 'Escríbelos solo aquí, y solo si estás pagando esto ahora.',
    boxShowCards: 'Seguir',
    boxWhichCard: '¿Qué tarjeta?',
    boxNoCards: 'No hay ninguna tarjeta guardada que pueda pagar esto.',
    boxCardForAll:
      'Desde ahora se le cobran solas a esta tarjeta todas las membresías que pagas aquí, también una cuenta que falló antes. Puedes cambiarlo en tu cuenta.',
    repeats: (price, often, from) =>
      `Después, ${price} ${often}, desde el ${from}, hasta que la termines.`,
    keepsCard:
      'Guardamos esta tarjeta en Stripe. Desde ahora se le cobran solas todas las membresías que pagas aquí, también una cuenta que falló antes. Puedes cambiarlo en tu cuenta.',
    saveTitle: 'Guardar una tarjeta',
    save: 'Guardar la tarjeta',
    saved: 'La tarjeta está guardada.',
    notSaved:
      'Tu banco dijo que no, y la tarjeta no se guardó. Puedes intentarlo de nuevo o usar otra.',
    notThereYet: 'La tarjeta todavía no está.',
  },
);

export const owned = both(
  {
    memberships: 'Memberships',
    states: {
      pending: 'Begins soon',
      active: 'Active',
      frozen: 'On a break',
      past_due: 'On hold until it is paid',
      ending: 'Ends soon',
      ended: 'Ended',
    },
    nextBill: (day: string) => `Next bill on ${day}`,
    endsOn: (day: string) => `Until ${day}`,
    paysWith: (card: string) => `Paid with ${card}`,
    owed: (price: string, day: string) => `${price} is not paid yet, for the time from ${day}.`,
    nextTry: (day: string) => `We try the card again on ${day}.`,
    failures: {
      declined: 'Your bank said no to the card.',
      declined_for_good: 'Your bank says that the card will not work again.',
      needs_person: 'Your bank wants you to confirm it. Pay it here to do that.',
    },
    payNow: 'Pay it now',
    bills: 'What you still have to pay',
    billOf: (time: string) => `Your session on ${time}`,
    payBy: (day: string) => `to be paid by ${day}`,
    atStudio: 'you can pay it at the studio',
    onHold: 'The studio is looking at it, and nothing is charged until then',
    leave: 'Leave',
    leaveThis: (name: string) => `Leave: ${name}`,
    keep: 'Stay after all',
    passes: 'What you can use',
    left: (count: number) => `${visits.en(count)} left`,
    unlimited: 'As many visits as you like',
    usableUntil: (day: string) => `until ${day}`,
    paused: 'On hold',
    cards: 'Saved cards',
    inUse: 'Memberships are charged to this one',
    use: 'Use for memberships',
    useThis: (card: string) => `Use for memberships: ${card}`,
    useWhy:
      'All memberships that you pay for at this business are charged to this card from now on. A bill that is not paid yet is charged to it at once.',
    removeThis: (card: string) => `Remove ${card}`,
    removeWhy:
      'If you have another card here, memberships are charged to that one from now on, and a bill that is not paid yet is charged to it at once.',
    addCard: 'Save another card',
    ends: (month: string) => `Ends ${month}`,
  },
  {
    memberships: 'Membresías',
    states: {
      pending: 'Empieza pronto',
      active: 'Activa',
      frozen: 'En descanso',
      past_due: 'En pausa hasta que se pague',
      ending: 'Termina pronto',
      ended: 'Terminada',
    },
    nextBill: (day) => `Próximo cobro el ${day}`,
    endsOn: (day) => `Hasta el ${day}`,
    paysWith: (card) => `Se paga con ${card}`,
    owed: (price, day) => `Faltan por pagar ${price}, por el tiempo desde el ${day}.`,
    nextTry: (day) => `Probamos la tarjeta otra vez el ${day}.`,
    failures: {
      declined: 'Tu banco rechazó la tarjeta.',
      declined_for_good: 'Tu banco dice que la tarjeta no volverá a funcionar.',
      needs_person: 'Tu banco quiere que lo confirmes. Págalo aquí para hacerlo.',
    },
    payNow: 'Pagarlo ahora',
    bills: 'Lo que te falta por pagar',
    billOf: (time) => `Tu sesión del ${time}`,
    payBy: (day) => `se paga hasta el ${day}`,
    atStudio: 'puedes pagarlo en el estudio',
    onHold: 'El estudio lo está revisando, y hasta entonces no se cobra nada',
    leave: 'Dejarla',
    leaveThis: (name) => `Dejarla: ${name}`,
    keep: 'Quedarme',
    passes: 'Lo que puedes usar',
    left: (count) => (count === 1 ? 'Queda 1 visita' : `Quedan ${count} visitas`),
    unlimited: 'Todas las visitas que quieras',
    usableUntil: (day) => `hasta el ${day}`,
    paused: 'En pausa',
    cards: 'Tarjetas guardadas',
    inUse: 'Las membresías se cobran a esta',
    use: 'Usar para las membresías',
    useThis: (card) => `Usar para las membresías: ${card}`,
    useWhy:
      'Desde ahora se cobran a esta tarjeta todas las membresías que pagas en este negocio. Una cuenta que falta por pagar se le cobra enseguida.',
    removeThis: (card) => `Quitar ${card}`,
    removeWhy:
      'Si tienes otra tarjeta aquí, desde ahora las membresías se cobran a esa, y una cuenta que falta por pagar se le cobra enseguida.',
    addCard: 'Guardar otra tarjeta',
    ends: (month) => `Vence ${month}`,
  },
);
