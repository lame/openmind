import { both } from '../both.ts';

/** Text messages: the studio's account at Twilio, and whether someone wants them. */
export const texts = both(
  {
    mean: 'Reminders, a free place, a class that is cancelled or moved, and the question for a substitute can also go out as text messages. They go through your own account at Twilio, and you pay Twilio for them. The email goes out as well, always.',
    needs:
      'You need an account at Twilio with a phone number in a messaging service, and an API key. In the United States you also have to register there as a sender before the phone companies let your texts through, which can take weeks.',
    connect: 'Connect Twilio',
    newKeys: 'Enter new keys',
    states: {
      connecting: 'It works.',
      working: 'It works.',
      needs_sign_in: 'Twilio refuses the keys. Until there are new ones, everything goes by email.',
      paused: 'It is paused. Everything goes by email.',
      removed: 'Not connected. Everything goes by email.',
    },
    account: 'Account SID',
    accountHint: 'It begins with AC.',
    key: 'API key SID',
    keyHint: 'It begins with SK. Make a key for this alone, so that you can take it back.',
    secret: 'Secret of the API key',
    secretHint: 'Twilio shows it once, when the key is made.',
    service: 'Messaging service SID',
    serviceHint: 'It begins with MG.',
    registration: 'Sender in the United States',
    registrations: {
      none: 'Not registered. The phone companies there block texts from an ordinary number until you are. A toll-free number is registered on its own, which does not show here.',
      waiting: 'Waiting for the phone companies. Until they agree, texts may not arrive.',
      approved: 'Registered.',
      refused: 'Refused. Look at Twilio for the reason.',
      unknown: 'We could not read this from Twilio. Look there for how far it is.',
    },
    answers: 'When someone writes STOP',
    heard: 'We hear of it at once, and they get no more texts.',
    notHeard:
      'Twilio stops the texts, but does not tell us yet. In your messaging service, under Integration, choose to send a webhook for incoming messages instead of using the one of each number, and write this address there:',
    used: 'This month',
    usedOf: (used: string, limit: string) => `${used} of ${limit} parts`,
    usedWhy:
      'A text of up to 160 letters is one part, or 70 with a letter such as í. Above the limit, only emails go out.',
    check: 'Check again',
    checkedAt: (when: string) => `Last checked ${when}`,
    limit: 'Change the limit',
    limitField: 'The most parts in a month',
    limitHint: 'A whole number up to 50,000. With 0, no text goes out.',
    disconnect: 'Disconnect',
    disconnectWhy:
      'Everything goes by email after this. Your account and your numbers stay at Twilio, and so does the address that answers go to. Who wanted texts stays on record.',
    mine: 'Text messages',
    mineWhy:
      'Reminders, a free place, and changes to what you booked. If you teach, also the question whether you can give a class for someone else. The email comes as well.',
    want: 'Send me text messages about my bookings and classes',
    phone: 'Mobile number',
    phoneHint: 'With the country, such as +1 305 555 0123.',
    terms:
      'How many you get depends on what you book and teach. Message and data rates may apply. Reply STOP to any of them to end them, or HELP for help. They are never advertising.',
    stopped:
      'You wrote STOP, so nothing is sent. To get texts again, first write START to the number they came from, and then turn them on here.',
  },
  {
    mean: 'Los recordatorios, un lugar libre, una clase que se cancela o se mueve y la pregunta por una sustitución también pueden salir como mensajes de texto. Van por tu propia cuenta de Twilio, y tú se los pagas a Twilio. El correo sale también, siempre.',
    needs:
      'Necesitas una cuenta de Twilio con un número de teléfono en un servicio de mensajería (messaging service) y una clave de API. En Estados Unidos, además, tienes que registrarte allí como remitente antes de que las compañías telefónicas dejen pasar tus mensajes, y eso puede tardar semanas.',
    connect: 'Conectar Twilio',
    newKeys: 'Escribir claves nuevas',
    states: {
      connecting: 'Funciona.',
      working: 'Funciona.',
      needs_sign_in: 'Twilio rechaza las claves. Hasta que haya otras, todo sale por correo.',
      paused: 'Está en pausa. Todo sale por correo.',
      removed: 'Sin conectar. Todo sale por correo.',
    },
    account: 'SID de la cuenta',
    accountHint: 'Empieza con AC.',
    key: 'SID de la clave de API',
    keyHint: 'Empieza con SK. Crea una clave solo para esto, para poder retirarla.',
    secret: 'Secreto de la clave de API',
    secretHint: 'Twilio lo muestra una sola vez, al crear la clave.',
    service: 'SID del servicio de mensajería',
    serviceHint: 'Empieza con MG.',
    registration: 'Remitente en Estados Unidos',
    registrations: {
      none: 'Sin registrar. Allí las compañías telefónicas bloquean los mensajes de un número común hasta que lo estés. Un número gratuito (toll-free) se registra aparte, y eso no se ve aquí.',
      waiting:
        'En espera de las compañías telefónicas. Hasta que acepten, puede que los mensajes no lleguen.',
      approved: 'Registrado.',
      refused: 'Rechazado. Mira en Twilio por qué.',
      unknown: 'No pudimos leerlo de Twilio. Mira allí cómo va.',
    },
    answers: 'Cuando alguien escribe STOP',
    heard: 'Nos enteramos enseguida, y ya no recibe más mensajes.',
    notHeard:
      'Twilio detiene los mensajes, pero todavía no nos avisa. En tu servicio de mensajería, en Integration, elige enviar un webhook para los mensajes que llegan en lugar de usar el de cada número, y escribe allí esta dirección:',
    used: 'Este mes',
    usedOf: (used: string, limit: string) => `${used} de ${limit} partes`,
    usedWhy:
      'Un mensaje de hasta 160 letras es una parte, o de 70 si lleva una letra como la í. Por encima del límite solo salen correos.',
    check: 'Volver a comprobar',
    checkedAt: (when: string) => `Última comprobación: ${when}`,
    limit: 'Cambiar el límite',
    limitField: 'Máximo de partes al mes',
    limitHint: 'Un número entero hasta 50 000. Con 0 no sale ningún mensaje.',
    disconnect: 'Desconectar',
    disconnectWhy:
      'Después todo sale por correo. Tu cuenta y tus números siguen en Twilio, y también la dirección a la que van las respuestas. Queda anotado quién quería mensajes.',
    mine: 'Mensajes de texto',
    mineWhy:
      'Recordatorios, un lugar libre y cambios en lo que reservaste. Si das clases, también la pregunta de si puedes dar una por otra persona. El correo llega también.',
    want: 'Quiero mensajes de texto sobre mis reservas y clases',
    phone: 'Número de celular',
    phoneHint: 'Con el país, por ejemplo +1 305 555 0123.',
    terms:
      'Cuántos recibes depende de lo que reserves y enseñes. Pueden aplicarse tarifas de mensajes y datos. Responde STOP a cualquiera para no recibir más, o HELP para pedir ayuda. Nunca son publicidad.',
    stopped:
      'Escribiste STOP, así que no se envía nada. Para volver a recibirlos, primero escribe START al número del que llegaban y después actívalos aquí.',
  },
);
