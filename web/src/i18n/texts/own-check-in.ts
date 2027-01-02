import { both } from '../both.ts';

/** For the studio that lets clients check themselves in. */
export const ownCheckIn = both(
  {
    title: 'Check-in by phone',
    why: 'Clients hold their phone to a tag at your desk, or scan a code there, and check themselves in.',
    when: 'It works for their own booking of that day, and for those they may book for, from 30 minutes before the start to 15 minutes after it.',
    trust:
      'The address on the tag never changes. Whoever keeps it could check in without being there, so the list of who comes says who did it by themselves.',
    isOn: 'It is on',
    isOff: 'It is off',
    turnOn: 'Turn it on',
    turnOff: 'Turn it off',
    sheet: 'The code for your desk',
    scan: 'Check in here',
    how: 'Scan the code with the camera of your phone.',
    address:
      'Check that this is the address your clients use, because a printed code or a locked tag keeps it. If the address of your studio changes, make new ones.',
    codeOf: (studio: string) => `The code to check in at ${studio}`,
    print: 'Print it',
    save: 'Save the code as a picture',
    notSaved: 'This browser could not save the picture.',
    copy: 'Copy the address',
    tag: 'To make a tag for tapping',
    steps: [
      'Buy an NFC sticker that can be written, such as one with an NTAG213 chip. For a metal surface, it has to be made for metal.',
      'Copy the address above, and send it to your phone.',
      'Get an app on your phone that writes NFC tags. In it, write the address to the sticker as a web address.',
      'Hold another phone to the sticker. The page to check in should open there.',
      'If the app can lock the sticker, do that once it works. Then nobody can write another address to it. It cannot be undone.',
      'Put it on the desk, beside the printed code. Some phones cannot tap, and use the code.',
    ],
  },
  {
    title: 'Llegada con el teléfono',
    why: 'Los clientes acercan su teléfono a una etiqueta en tu recepción, o escanean un código, y registran su llegada.',
    when: 'Funciona para su propia reserva de ese día y la de las personas por las que pueden reservar, desde 30 minutos antes del inicio hasta 15 minutos después.',
    trust:
      'La dirección de la etiqueta nunca cambia. Quien la guarde podría registrarse sin estar allí, así que la lista de quién viene dice quién lo hizo por su cuenta.',
    isOn: 'Está activado',
    isOff: 'Está desactivado',
    turnOn: 'Activar',
    turnOff: 'Desactivar',
    sheet: 'El código para tu recepción',
    scan: 'Registra tu llegada aquí',
    how: 'Escanea el código con la cámara de tu teléfono.',
    address:
      'Comprueba que esta sea la dirección que usan tus clientes, porque un código impreso o una etiqueta bloqueada la guarda. Si cambia la dirección de tu estudio, haz nuevos códigos y etiquetas.',
    codeOf: (studio) => `El código para registrar la llegada en ${studio}`,
    print: 'Imprimir',
    save: 'Guardar el código como imagen',
    notSaved: 'Este navegador no pudo guardar la imagen.',
    copy: 'Copiar la dirección',
    tag: 'Para hacer una etiqueta',
    steps: [
      'Compra una etiqueta NFC que se pueda grabar, por ejemplo con un chip NTAG213. Para una superficie de metal, tiene que ser especial para metal.',
      'Copia la dirección de arriba y envíala a tu teléfono.',
      'Instala en tu teléfono una aplicación que grabe etiquetas NFC. Con ella, graba la dirección en la etiqueta como dirección web.',
      'Acerca otro teléfono a la etiqueta. Debe abrirse la página para registrar la llegada.',
      'Si la aplicación puede bloquear la etiqueta, hazlo cuando funcione. Así nadie puede grabar otra dirección. No se puede deshacer.',
      'Ponla en la recepción, junto al código impreso. Algunos teléfonos no leen etiquetas y usan el código.',
    ],
  },
);
