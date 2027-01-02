import { both } from '../both.ts';

export const photos = both(
  {
    add: 'Add a photo',
    change: 'Change the photo',
    remove: 'Remove the photo',
    save: 'Save the photo',
    yours: 'Your photo',
    yoursAndTheirs: 'Your photo and those of the people you look after',
    whyYours:
      'It is optional. It helps the front desk and your instructors to know who you are when you come in. Only the studio’s staff see it, and whoever may book for you. Once you remove it, nobody here sees it anymore.',
    take: 'Take the photo',
    view: 'What the camera sees',
    file: 'Or choose a picture from this device',
    noCamera: 'The camera can’t be used here. You can choose a picture instead.',
    unread: 'This picture can’t be read. Try another one.',
    why: {
      desk: 'Ask them first. The front desk and their instructors see it. They can see it and remove it in their account.',
      self: 'Look into the camera. Only the middle of the picture is kept.',
    },
  },
  {
    add: 'Añadir una foto',
    change: 'Cambiar la foto',
    remove: 'Quitar la foto',
    save: 'Guardar la foto',
    yours: 'Tu foto',
    yoursAndTheirs: 'Tu foto y las de las personas a tu cargo',
    whyYours:
      'Es opcional. Ayuda a la recepción y a tus instructores a saber quién eres cuando llegas. Solo la ven el personal del estudio y quien puede reservar por ti. Cuando la quitas, aquí ya nadie la ve.',
    take: 'Tomar la foto',
    view: 'Lo que ve la cámara',
    file: 'O elige una imagen de este dispositivo',
    noCamera: 'Aquí no se puede usar la cámara. Puedes elegir una imagen.',
    unread: 'Esta imagen no se puede leer. Prueba con otra.',
    why: {
      desk: 'Pregúntale primero. La ven la recepción y sus instructores. Puede verla y quitarla en su cuenta.',
      self: 'Mira a la cámara. Solo se guarda el centro de la imagen.',
    },
  },
);
