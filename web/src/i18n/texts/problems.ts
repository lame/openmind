import type { Schemas } from '../../api/client.ts';
import { both } from '../both.ts';

type Texts = Readonly<Record<Schemas['ProblemCode'], string>>;
type FieldTexts = Readonly<Record<Schemas['FieldCode'], string>>;

const broken = 'Something went wrong. If you ask for help, mention {reference}.';
const roto = 'Algo salió mal. Si pides ayuda, menciona {reference}.';

/** What is in braces is filled in with what the server says about it. */
export const problems = both<Texts>(
  {
    unreadable_request: broken,
    too_large: 'That is too large to send.',
    wrong_fields: 'Please look at the marked fields.',
    needs_idempotency_key: broken,
    key_used_before: broken,
    needs_sign_in: 'Please sign in first.',
    needs_fresh_sign_in: 'Please sign in again first.',
    needs_strong_sign_in: 'This needs a second step at sign-in. You can add one in your account.',
    not_allowed: 'Your role does not include this.',
    needs_person: 'Only a person can do this.',
    not_found: 'It is not there any more.',
    changed_meanwhile: 'Someone else changed this meanwhile. Look at it again, then repeat it.',
    wrong_code: 'That is not the right code.',
    code_over: 'That code no longer works. Please ask for a new one.',
    too_many_requests: 'That was tried too often. Please wait {minutes} minutes.',
    wrong_password: 'The email or the password is not right.',
    shown_once: 'This was done, and its answer was shown only once.',
    use_email_code: 'Please sign in with a code by email this time.',
    already_there: 'It is there already. Remove it first.',
    unknown_program:
      'This program does not say who it is, or wants to send you somewhere it did not name.',
    last_owner: 'Someone has to stay the owner.',
    wrong_moment: 'That does not fit any more, because it has moved on since.',
    post_not_ready: 'The network would not take this post yet.',
    daily_limit: 'The network takes no more posts within a day.',
    in_use: 'It is still in use, so it cannot be removed yet.',
    room_taken: 'The room is taken on {day}.',
    instructor_taken: 'The instructor has another class on {day}.',
    clock_change: 'The clocks change on {day}, so this time does not work that day.',
    not_open: 'It is cancelled or over.',
    already_set_up: 'This studio is set up already.',
    not_set_up: 'This studio is not set up yet.',
    unavailable: broken,
    service_unavailable: 'The other service did not answer. Please try again in a moment.',
  },
  {
    unreadable_request: roto,
    too_large: 'Es demasiado grande para enviarlo.',
    wrong_fields: 'Revisa los campos marcados.',
    needs_idempotency_key: roto,
    key_used_before: roto,
    needs_sign_in: 'Primero tienes que entrar.',
    needs_fresh_sign_in: 'Primero tienes que entrar de nuevo.',
    needs_strong_sign_in:
      'Para esto hace falta un segundo paso al entrar. Puedes agregarlo en tu cuenta.',
    not_allowed: 'Tu rol no incluye esto.',
    needs_person: 'Solo una persona puede hacer esto.',
    not_found: 'Ya no está ahí.',
    changed_meanwhile: 'Otra persona lo cambió mientras tanto. Míralo de nuevo y repítelo.',
    wrong_code: 'Ese no es el código correcto.',
    code_over: 'Ese código ya no sirve. Pide uno nuevo.',
    too_many_requests: 'Se intentó demasiadas veces. Espera {minutes} minutos.',
    wrong_password: 'El correo o la contraseña no es correcta.',
    shown_once: 'Ya se hizo, y la respuesta se mostró una sola vez.',
    use_email_code: 'Esta vez entra con un código por correo.',
    already_there: 'Ya está ahí. Primero quítalo.',
    unknown_program: 'Este programa no dice quién es, o quiere enviarte a un lugar que no nombró.',
    last_owner: 'Alguien tiene que seguir siendo la persona dueña.',
    wrong_moment: 'Eso ya no corresponde, porque algo cambió desde entonces.',
    post_not_ready: 'La red todavía no aceptaría esta publicación.',
    daily_limit: 'La red no acepta más publicaciones en un día.',
    in_use: 'Todavía se usa, así que no se puede quitar.',
    room_taken: 'La sala está ocupada el {day}.',
    instructor_taken: 'La persona que enseña tiene otra clase el {day}.',
    clock_change: 'El {day} cambia la hora, así que ese día no funciona este horario.',
    not_open: 'Está cancelado o ya terminó.',
    already_set_up: 'Este estudio ya está configurado.',
    not_set_up: 'Este estudio todavía no está configurado.',
    unavailable: roto,
    service_unavailable: 'El otro servicio no respondió. Inténtalo de nuevo en un momento.',
  },
);

export const wrongFields = both<FieldTexts>(
  {
    missing: 'This is missing.',
    too_short: 'This is too short.',
    too_long: 'This is too long.',
    wrong_form: 'This does not fit here.',
    well_known: 'Too many people use this one. Please choose another.',
    taken: 'Another one has this name.',
  },
  {
    missing: 'Falta esto.',
    too_short: 'Es demasiado corto.',
    too_long: 'Es demasiado largo.',
    wrong_form: 'Esto no va aquí.',
    well_known: 'Demasiada gente usa esta. Elige otra.',
    taken: 'Ya hay otro con este nombre.',
  },
);
