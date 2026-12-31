import { both } from '../both.ts';

export const variables = both(
  {
    why: 'What this installation needs from other services, such as addresses and keys. Every value is kept encrypted.',
    forWhom: 'For what',
    places: { live: 'Live', test: 'All tests' },
    placesWhy: {
      live: 'This is what your clients see. A change counts at once.',
      test: 'For every deployment you try things out in. None of them ever gets a value that is live.',
      deployment:
        'Counts in this test deployment only. Where nothing is set here, that of all tests counts.',
    },
    from: {
      here: 'Set here',
      tests: 'From all tests',
      cloudflare: 'From Cloudflare',
      nowhere: 'Not set',
    },
    about: {
      EMAIL_FROM: 'The address that sign-in codes, bookings and receipts come from.',
      MARKETING_FROM: 'The address that news and offers come from.',
      RESEND_KEY: 'The key of your account at Resend, which sends news and offers.',
      GOOGLE_APP_ID:
        'The ID of the app you registered with Google, to connect Google Calendar and Google Drive.',
      GOOGLE_APP_SECRET: 'The secret that belongs to that ID.',
      MAILCHIMP_APP_ID: 'The ID of the app you registered with Mailchimp.',
      MAILCHIMP_APP_SECRET: 'The secret that belongs to that ID.',
      MINDBODY_APP_KEY: 'The key that Mindbody gave you as a developer.',
      RESEND_NEWS_KEY: 'Shows that news about your emails really comes from Resend.',
      SES_KEY_ID:
        'The first half of the key to Amazon SES, which can send news and offers instead of Resend.',
      SES_SECRET_KEY: 'The other half, which is secret.',
      SES_REGION: 'Where at Amazon your emails are sent from.',
      SES_NEWS_KEY: 'Shows that news about your emails really comes from Amazon.',
      CLOUDFLARE_ACCOUNT_ID:
        'The account at Cloudflare that keeps your videos and gives you live rooms.',
      STREAM_TOKEN: 'A key that may use Stream there, which keeps the videos.',
      REALTIME_TOKEN:
        'A key that may use Realtime there, which gives webinars and meetings their rooms.',
      TURNSTILE_SITE_KEY: 'Names the check for robots of Cloudflare Turnstile to the browser.',
      TURNSTILE_SECRET_KEY: 'With it, our server asks Turnstile whether a person answered.',
    },
    without: {
      EMAIL_FROM: 'Without it, no email is sent. People can still sign in with a passkey.',
      MARKETING_FROM: 'Without it, no news or offers are sent.',
      RESEND_KEY: 'Without it, news and offers are sent only if Amazon SES is set up.',
      GOOGLE_APP_ID: 'Without it, no app of Google can be connected.',
      GOOGLE_APP_SECRET: 'Without it, no app of Google can be connected.',
      MAILCHIMP_APP_ID: 'Without it, Mailchimp can only be connected with a pasted key.',
      MAILCHIMP_APP_SECRET: 'Without it, Mailchimp can only be connected with a pasted key.',
      MINDBODY_APP_KEY: 'Without it, a studio can only be brought over from Mindbody with files.',
      RESEND_NEWS_KEY:
        'Without it, nobody here hears from Resend that an address does not work or that someone marked an email as spam.',
      SES_KEY_ID: 'Without it, Amazon SES is not used.',
      SES_SECRET_KEY: 'Without it, Amazon SES is not used.',
      SES_REGION: 'Without it, Amazon SES is not used.',
      SES_NEWS_KEY:
        'Without it, nobody here hears from Amazon that an address does not work or that someone marked an email as spam.',
      CLOUDFLARE_ACCOUNT_ID: 'Without it, there are no videos and no live rooms.',
      STREAM_TOKEN: 'Without it, no video can be added or watched.',
      REALTIME_TOKEN: 'Without it, a webinar can only lead to a room at another address.',
      TURNSTILE_SITE_KEY:
        'Without it, the payment box asks nobody whether they are a person. Too many declined cards still stop someone.',
      TURNSTILE_SECRET_KEY:
        'Without it, the payment box asks nobody whether they are a person. Too many declined cards still stop someone.',
    },
    hints: {
      EMAIL_FROM: 'Such as studio@example.com. Cloudflare must be allowed to send from it.',
      MARKETING_FROM:
        'Such as Harbour Yoga <news@example.com>. Resend or Amazon must know the domain.',
      RESEND_KEY: 'It begins with re_. One that may only send is enough.',
      GOOGLE_APP_ID:
        'It ends with .apps.googleusercontent.com. Connected apps says how to register one.',
      GOOGLE_APP_SECRET: 'Google shows it when you make the client.',
      MAILCHIMP_APP_ID: 'A long number. Connected apps says how to register one.',
      MAILCHIMP_APP_SECRET: 'Mailchimp shows it when you register the app.',
      MINDBODY_APP_KEY: 'Mindbody shows it on its page for developers, under API keys.',
      RESEND_NEWS_KEY:
        'It begins with whsec_. Resend shows it when you add a webhook there. Its address is that of this app with /hooks/resend at the end, and it is for the events bounced, complained and suppressed.',
      SES_KEY_ID:
        'It begins with AKIA. Make a user at Amazon that may only do ses:SendEmail, and an access key for it. Once this, the secret key and the region are set, news and offers go through Amazon and no longer through Resend.',
      SES_SECRET_KEY: 'Amazon shows it once, together with the key ID.',
      SES_REGION: 'Such as us-east-1. It is where your domain is verified in Amazon SES.',
      SES_NEWS_KEY:
        'Make up 32 letters and digits or more, and note them, because they are not shown again. Then make a standard topic in Amazon SNS, in the same region. In Amazon SES, open your domain, and choose this topic under Notifications for bounces and complaints. Last, subscribe this address to it by HTTPS: that of this app with /hooks/ses/ and these letters at the end.',
      CLOUDFLARE_ACCOUNT_ID:
        '32 letters and digits. Cloudflare shows it on the overview of the account.',
      STREAM_TOKEN:
        'Make it at Cloudflare under API tokens, with the right to edit Stream and nothing else.',
      REALTIME_TOKEN:
        'Make it at Cloudflare under API tokens, with the right to edit Realtime and nothing else.',
      TURNSTILE_SITE_KEY: 'Cloudflare shows it with the widget, under Turnstile.',
      TURNSTILE_SECRET_KEY: 'Cloudflare shows it with the widget, under Turnstile.',
    },
    value: 'Value',
    set: 'Set',
    change: 'Change',
    secret: 'Secret',
    isHidden: 'It is set, and never shown again.',
    sealed: 'It cannot be shown again afterwards, only changed.',
    when: {
      live: 'It counts at once.',
      test: 'Test deployments that are running have it within five minutes.',
      deployment: 'If it is running, it has it within five minutes.',
    },
    broken: 'Set it again',
    brokenWhy: 'It cannot be read, because ROOT_SECRET is another one now.',
    changed: (person: string, at: string) => `Set by ${person}, ${at}`,
    removeWhy: {
      live: 'Then what was given at Cloudflare counts, if there is any.',
      test: 'Then test deployments without a value of their own have none, unless Cloudflare gave them one.',
      deployment: 'Then the value for all tests counts here again, if there is one.',
    },
    deployments: 'Test deployments',
    deploymentsWhy: 'Each one is listed here once it has asked for its values.',
    noDeployments: 'None has asked yet.',
    seen: (at: string) => `Last asked ${at}`,
    neverSeen: 'Has not asked yet',
    ownValues: (count: number) =>
      count === 0
        ? 'no values of its own'
        : count === 1
          ? '1 value of its own'
          : `${count} values of its own`,
    another: 'Set values for another one',
    deploymentName: 'Name',
    deploymentNameHint: 'As at the start of its address, such as pr-12.',
    goOn: 'Continue',
    forget: 'Forget this deployment',
    forgetWhy:
      'It leaves the list, with the values that are its own. If it still runs, it comes back when it asks again.',
    testKey: 'Key for test deployments',
    testKeyWhy:
      'With this key a test deployment gets the values for tests. Whoever has it can read all of those, but nothing that is live.',
    noKey: 'There is none yet, so test deployments get no values from here.',
    keyMade: (at: string) => `Made ${at}`,
    makeKey: 'Make the key',
    makeKeyWhy: 'You make it once, for all test deployments together.',
    newKey: 'Make a new one',
    newKeyWhy:
      'The key before it stops working at once. Test deployments that run lose their values when they next wake, until you give them the new key.',
    takeKeyBack: 'Take it back',
    takeKeyBackWhy: 'From then on, no test deployment gets a value from here.',
    copyNow: 'Copy this key now. It is not shown again.',
    putIt: 'Then give it to Cloudflare. New test deployments start with it:',
    putInOne: 'One that is there already needs it by its own name:',
    elsewhere: 'Not on this page',
    elsewhereWhy:
      'ROOT_SECRET, which encrypts all of this, and SETUP_CODE stay at Cloudflare. The keys of Stripe are under Payments.',
    thisIsTest: 'This is a test deployment',
    thisIsTestWhy:
      'It gets its values from the live one. Change them there. If all are missing, look whether TEST_KEY at Cloudflare is the newest key.',
  },
  {
    why: 'Lo que esta instalación necesita de otros servicios, como direcciones y claves. Cada valor se guarda cifrado.',
    forWhom: 'Para qué',
    places: { live: 'En vivo', test: 'Todas las pruebas' },
    placesWhy: {
      live: 'Esto es lo que ven tus clientes. Un cambio cuenta de inmediato.',
      test: 'Para cada despliegue en el que pruebas cosas. Ninguno recibe jamás un valor que está en vivo.',
      deployment:
        'Cuenta solo en este despliegue de prueba. Donde no hay nada puesto aquí, cuenta el de todas las pruebas.',
    },
    from: {
      here: 'Puesto aquí',
      tests: 'De todas las pruebas',
      cloudflare: 'De Cloudflare',
      nowhere: 'Sin valor',
    },
    about: {
      EMAIL_FROM:
        'La dirección desde la que salen los códigos para entrar, las reservas y los recibos.',
      MARKETING_FROM: 'La dirección desde la que salen las noticias y ofertas.',
      RESEND_KEY: 'La clave de tu cuenta de Resend, que envía las noticias y ofertas.',
      GOOGLE_APP_ID:
        'El ID de la app que registraste con Google, para conectar Google Calendar y Google Drive.',
      GOOGLE_APP_SECRET: 'El secreto que corresponde a ese ID.',
      MAILCHIMP_APP_ID: 'El ID de la app que registraste con Mailchimp.',
      MAILCHIMP_APP_SECRET: 'El secreto que corresponde a ese ID.',
      MINDBODY_APP_KEY: 'La clave que Mindbody te dio como desarrollador.',
      RESEND_NEWS_KEY: 'Demuestra que los avisos sobre tus correos vienen de verdad de Resend.',
      SES_KEY_ID:
        'La primera mitad de la clave de Amazon SES, que puede enviar las noticias y ofertas en vez de Resend.',
      SES_SECRET_KEY: 'La otra mitad, que es secreta.',
      SES_REGION: 'Desde qué lugar de Amazon salen tus correos.',
      SES_NEWS_KEY: 'Demuestra que los avisos sobre tus correos vienen de verdad de Amazon.',
      CLOUDFLARE_ACCOUNT_ID: 'La cuenta de Cloudflare que guarda tus videos y te da salas en vivo.',
      STREAM_TOKEN: 'Una clave que puede usar allí Stream, que guarda los videos.',
      REALTIME_TOKEN:
        'Una clave que puede usar allí Realtime, que da las salas de los seminarios y reuniones.',
      TURNSTILE_SITE_KEY:
        'Identifica ante el navegador la comprobación de robots de Cloudflare Turnstile.',
      TURNSTILE_SECRET_KEY:
        'Con ella, nuestro servidor le pregunta a Turnstile si respondió una persona.',
    },
    without: {
      EMAIL_FROM:
        'Sin ella no se envía ningún correo. Igual se puede entrar con una llave de acceso.',
      MARKETING_FROM: 'Sin ella no se envían noticias ni ofertas.',
      RESEND_KEY: 'Sin ella solo se envían noticias y ofertas si Amazon SES está configurado.',
      GOOGLE_APP_ID: 'Sin él no se puede conectar ninguna app de Google.',
      GOOGLE_APP_SECRET: 'Sin él no se puede conectar ninguna app de Google.',
      MAILCHIMP_APP_ID: 'Sin él, Mailchimp solo se conecta con una clave pegada.',
      MAILCHIMP_APP_SECRET: 'Sin él, Mailchimp solo se conecta con una clave pegada.',
      MINDBODY_APP_KEY: 'Sin ella, un estudio solo se puede traer de Mindbody con archivos.',
      RESEND_NEWS_KEY:
        'Sin ella nadie se entera aquí, por Resend, de que una dirección no funciona o de que alguien marcó un correo como spam.',
      SES_KEY_ID: 'Sin ella no se usa Amazon SES.',
      SES_SECRET_KEY: 'Sin ella no se usa Amazon SES.',
      SES_REGION: 'Sin ella no se usa Amazon SES.',
      SES_NEWS_KEY:
        'Sin ella nadie se entera aquí, por Amazon, de que una dirección no funciona o de que alguien marcó un correo como spam.',
      CLOUDFLARE_ACCOUNT_ID: 'Sin ella no hay videos ni salas en vivo.',
      STREAM_TOKEN: 'Sin ella no se puede agregar ni ver ningún video.',
      REALTIME_TOKEN: 'Sin ella un seminario solo puede llevar a una sala en otra dirección.',
      TURNSTILE_SITE_KEY:
        'Sin ella, la caja de pago no le pregunta a nadie si es una persona. Demasiadas tarjetas rechazadas todavía frenan a alguien.',
      TURNSTILE_SECRET_KEY:
        'Sin ella, la caja de pago no le pregunta a nadie si es una persona. Demasiadas tarjetas rechazadas todavía frenan a alguien.',
    },
    hints: {
      EMAIL_FROM:
        'Por ejemplo, studio@example.com. Cloudflare debe tener permiso para enviar desde ella.',
      MARKETING_FROM:
        'Por ejemplo, Harbour Yoga <news@example.com>. Resend o Amazon debe conocer el dominio.',
      RESEND_KEY: 'Empieza con re_. Basta con una que solo pueda enviar.',
      GOOGLE_APP_ID:
        'Termina en .apps.googleusercontent.com. En Apps conectadas dice cómo registrar una.',
      GOOGLE_APP_SECRET: 'Google lo muestra cuando creas el cliente.',
      MAILCHIMP_APP_ID: 'Un número largo. En Apps conectadas dice cómo registrar una.',
      MAILCHIMP_APP_SECRET: 'Mailchimp lo muestra cuando registras la app.',
      MINDBODY_APP_KEY:
        'Mindbody la muestra en su página para desarrolladores, en las claves de API.',
      RESEND_NEWS_KEY:
        'Empieza con whsec_. Resend la muestra cuando agregas allí un webhook. Su dirección es la de esta app con /hooks/resend al final, y es para los eventos bounced, complained y suppressed.',
      SES_KEY_ID:
        'Empieza con AKIA. Crea en Amazon un usuario que solo pueda hacer ses:SendEmail, y una clave de acceso para él. Cuando están puestas esta, la clave secreta y la región, las noticias y ofertas salen por Amazon y ya no por Resend.',
      SES_SECRET_KEY: 'Amazon la muestra una sola vez, junto con el ID de la clave.',
      SES_REGION: 'Por ejemplo, us-east-1. Es donde tu dominio está verificado en Amazon SES.',
      SES_NEWS_KEY:
        'Inventa 32 letras y números o más, y anótalos, porque no se muestran otra vez. Luego crea un tema estándar en Amazon SNS, en la misma región. En Amazon SES, abre tu dominio y elige ese tema en las notificaciones de rebotes y quejas. Por último, suscribe a él por HTTPS esta dirección: la de esta app con /hooks/ses/ y esas letras al final.',
      CLOUDFLARE_ACCOUNT_ID:
        '32 letras y números. Cloudflare lo muestra en el resumen de la cuenta.',
      STREAM_TOKEN:
        'Créala en Cloudflare, en los tokens de API, con el permiso de editar Stream y nada más.',
      REALTIME_TOKEN:
        'Créala en Cloudflare, en los tokens de API, con el permiso de editar Realtime y nada más.',
      TURNSTILE_SITE_KEY: 'Cloudflare lo muestra con el widget, en Turnstile.',
      TURNSTILE_SECRET_KEY: 'Cloudflare lo muestra con el widget, en Turnstile.',
    },
    value: 'Valor',
    set: 'Poner',
    change: 'Cambiar',
    secret: 'Secreto',
    isHidden: 'Está puesto y no se muestra nunca más.',
    sealed: 'Después no se puede mostrar otra vez, solo cambiar.',
    when: {
      live: 'Cuenta de inmediato.',
      test: 'Los despliegues de prueba que están activos lo tienen en cinco minutos o menos.',
      deployment: 'Si está activo, lo tiene en cinco minutos o menos.',
    },
    broken: 'Ponlo otra vez',
    brokenWhy: 'No se puede leer, porque ROOT_SECRET ahora es otro.',
    changed: (person, at) => `Lo puso ${person}, ${at}`,
    removeWhy: {
      live: 'Entonces cuenta lo que se dio en Cloudflare, si hay algo.',
      test: 'Entonces los despliegues de prueba sin un valor propio no tienen ninguno, salvo que Cloudflare les haya dado uno.',
      deployment: 'Entonces aquí vuelve a contar el valor de todas las pruebas, si hay uno.',
    },
    deployments: 'Despliegues de prueba',
    deploymentsWhy: 'Cada uno aparece aquí cuando ha pedido sus valores.',
    noDeployments: 'Ninguno los ha pedido todavía.',
    seen: (at) => `Los pidió por última vez: ${at}`,
    neverSeen: 'Todavía no los ha pedido',
    ownValues: (count) =>
      count === 0
        ? 'sin valores propios'
        : count === 1
          ? '1 valor propio'
          : `${count} valores propios`,
    another: 'Poner valores para otro',
    deploymentName: 'Nombre',
    deploymentNameHint: 'Como al principio de su dirección, por ejemplo pr-12.',
    goOn: 'Continuar',
    forget: 'Olvidar este despliegue',
    forgetWhy:
      'Sale de la lista, con los valores que son suyos. Si sigue activo, vuelve cuando los pida otra vez.',
    testKey: 'Clave para despliegues de prueba',
    testKeyWhy:
      'Con esta clave un despliegue de prueba recibe los valores para pruebas. Quien la tiene puede leer todos esos, pero nada que esté en vivo.',
    noKey: 'Todavía no hay ninguna, así que los despliegues de prueba no reciben valores de aquí.',
    keyMade: (at) => `Creada: ${at}`,
    makeKey: 'Crear la clave',
    makeKeyWhy: 'Se crea una vez, para todos los despliegues de prueba juntos.',
    newKey: 'Crear una nueva',
    newKeyWhy:
      'La clave anterior deja de funcionar de inmediato. Los despliegues de prueba activos pierden sus valores la próxima vez que despiertan, hasta que les des la nueva.',
    takeKeyBack: 'Anularla',
    takeKeyBackWhy: 'Desde entonces ningún despliegue de prueba recibe un valor de aquí.',
    copyNow: 'Copia esta clave ahora. No se muestra otra vez.',
    putIt: 'Después dásela a Cloudflare. Los nuevos despliegues de prueba empiezan con ella:',
    putInOne: 'Uno que ya existe la necesita por su propio nombre:',
    elsewhere: 'Lo que no está en esta página',
    elsewhereWhy:
      'ROOT_SECRET, que cifra todo esto, y SETUP_CODE se quedan en Cloudflare. Las claves de Stripe están en Pagos.',
    thisIsTest: 'Este es un despliegue de prueba',
    thisIsTestWhy:
      'Recibe sus valores del que está en vivo. Cámbialos allí. Si faltan todos, mira si TEST_KEY en Cloudflare es la clave más nueva.',
  },
);
