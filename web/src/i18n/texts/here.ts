import { both } from '../both.ts';

/** Said to whoever taps the tag or scans the code at the desk. */
export const here = both(
  {
    title: 'Check in',
    signIn: 'Sign in, and check in with one press. Your email is enough.',
    noStudio: 'Hold your phone to the tag at the front desk, or scan the code there.',
    isOff: 'Here you check in at the front desk.',
    nothing: 'There is nothing here that you can check in to right now. The front desk can help.',
    toBookings: 'My bookings',
    checkIn: "I'm here",
    isHere: 'You are checked in',
    early: (time: string) => `You can check in from ${time}`,
    late: 'It has begun. Please check in at the front desk.',
    toPay: 'Still to pay. Please stop by the front desk.',
    formMissing: 'There is still a form to fill in.',
    toForms: 'Fill it in',
  },
  {
    title: 'Registrar llegada',
    signIn: 'Inicia sesión y avisa que llegaste con un toque. Tu correo es suficiente.',
    noStudio: 'Acerca tu teléfono a la etiqueta de la recepción, o escanea el código.',
    isOff: 'Aquí la llegada se registra en la recepción.',
    nothing:
      'Aquí no hay nada en lo que puedas registrar tu llegada ahora. En la recepción te ayudan.',
    toBookings: 'Mis reservas',
    checkIn: 'Ya llegué',
    isHere: 'Tu llegada está registrada',
    early: (time) => `Puedes registrar tu llegada desde el ${time}`,
    late: 'Ya empezó. Registra tu llegada en la recepción.',
    toPay: 'Falta pagar. Pasa por la recepción.',
    formMissing: 'Todavía falta llenar un formulario.',
    toForms: 'Llenarlo',
  },
);
