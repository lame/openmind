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
    needs_second_factor: 'Please show a second factor first. Then this opens.',
    last_second_factor:
      'Whoever works here keeps at least one second factor. Add another one first, then remove this one.',
    not_allowed: 'This is not open to you.',
    sign_in_blocked: 'You cannot sign in here with this. Please talk to the studio.',
    needs_person: 'Only a person can do this.',
    needs_robot_check: 'Please show that you are a person, then pay again.',
    on_our_pages_only: 'This is done on our own pages: {url}',
    origin_not_listed: 'The studio has not added this website yet.',
    site_key_over: 'The key of this website no longer works. Tell the studio.',
    turned_off_here: 'The studio has turned this off for this website.',
    not_in_try_out:
      'This is a try-out. Its cards are made up, and no real account can be used here.',
    not_found: 'It is not there any more.',
    changed_meanwhile: 'Someone else changed this meanwhile. Look at it again, then repeat it.',
    wrong_code: 'That is not the right code.',
    code_over: 'That code no longer works. Please ask for a new one.',
    too_many_requests: 'That was tried too often. Please try again in {minutes} min.',
    wrong_password: 'The email or the password is not right.',
    shown_once: 'This was done, and its answer was shown only once.',
    use_email_code: 'Please sign in with a code by email this time.',
    already_there: 'There is one already.',
    too_many_addresses: 'You have as many addresses as fit here. Remove one first.',
    address_taken:
      'This address belongs to another record here. If that is you too, ask the studio to join the two.',
    unknown_program:
      'This program does not say who it is, or wants to send you somewhere it did not name.',
    two_currencies: 'These studios have different currencies, so there is no sum. Choose one.',
    last_owner: 'Someone has to stay the owner.',
    wrong_moment: 'That does not fit any more, because it has moved on since.',
    post_not_ready: 'The network would not take this post yet.',
    daily_limit: 'The network takes no more posts within a day.',
    in_use: 'It is still in use, so it cannot be removed yet.',
    cannot_join: 'Something stands in the way of joining them. Compare the two again to see what.',
    room_taken: 'The room is taken on {day}.',
    instructor_taken: 'The instructor is not free then, on {day}.',
    time_taken: 'That time is no longer free.',
    someone_said_yes: 'Someone else has said yes already.',
    ask_first: 'This time can only be asked for.',
    clock_change: 'The clocks change on {day}, so this time does not work that day.',
    not_open: 'It is cancelled or over.',
    not_open_yet: 'Booking has not opened yet.',
    booking_closed: 'It is too late for that now.',
    session_full: 'Every place is taken.',
    no_usable_pass: 'There is no pass that can be used for this.',
    booked_elsewhere: 'There is another booking at that time.',
    course_only: 'This is part of a course. You join the whole course, not one session.',
    already_joined: 'They are in this course already.',
    needs_second_person:
      'Changes to this flag need two people. One plans the change, another one approves it.',
    not_live: 'This studio does not take bookings or payments here at the moment.',
    unknown_discount: 'This code does not work here. Look at how it is written.',
    discount_over: 'This code no longer works.',
    discount_used:
      'This code was used as often as it can be. A purchase that you began and did not finish counts for half an hour.',
    only_new_clients:
      'This code is for people who are new here, and not of the same family. It does not work for this purchase.',
    code_gives_nothing:
      'This code takes nothing off here. Leave it out, or keep it for a first purchase that costs something. It does not work for gift cards.',
    discount_not_for_this:
      'With this code there is nothing to pay, so it works for one thing at a time and for no membership. Ask the studio.',
    unknown_gift_card: 'There is no gift card with this code here. Check how it is written.',
    gift_card_over:
      'This gift card was used or paid back, has run out, or is on hold because of its payment.',
    no_cards: 'This studio does not take cards here at the moment.',
    reader_at_work: 'This reader still asks for another card.',
    does_not_fit: 'What you chose does not pay for this place, or the place is not yours.',
    pass_frozen: 'This pass is frozen. Unfreeze it first.',
    no_marketing_email:
      'This site has no email service for news and offers yet, so nothing was sent.',
    no_postal_address:
      'Each of these emails has to show where the studio is. Add the address of the studio first.',
    their_own_no: 'They said no themselves, so only they can say yes again.',
    needs_review: 'Someone else has to look at this task before it is done.',
    already_set_up: 'This studio is set up already.',
    not_set_up: 'This studio is not set up yet.',
    unavailable: broken,
    service_unavailable: 'The other service did not answer. Please try again in a moment.',
    rights_not_given:
      'Nothing was connected, because the box for this app was not ticked there. Start again and leave all boxes ticked.',
    app_not_registered: 'Nobody has registered an app with that provider for this studio yet.',
    not_set_up_here: 'The account at Cloudflare that this needs is not set up here yet.',
    no_room_for_video:
      'This video is longer than what still fits. There is room for {minutes} minutes. Remove some, or buy more room at Cloudflare.',
    studio_read_only: "The studio's pages can only be read for now.",
    studio_closed: 'This studio is closed for now.',
    moving: 'This studio is moving right now. Please try again in a few minutes.',
    moved: 'This studio has moved to {address}.',
    old_connection: 'This browser is too old for a safe connection. Update it, then try again.',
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
    needs_second_factor: 'Primero muestra un segundo factor. Luego se abre esto.',
    last_second_factor:
      'Quien trabaja aquí conserva al menos un segundo factor. Agrega otro primero y luego quita este.',
    not_allowed: 'No tienes acceso a esto.',
    sign_in_blocked: 'No puedes entrar aquí con estos datos. Habla con el estudio.',
    needs_person: 'Solo una persona puede hacer esto.',
    needs_robot_check: 'Demuestra que eres una persona y luego paga otra vez.',
    on_our_pages_only: 'Esto se hace en nuestras propias páginas: {url}',
    origin_not_listed: 'El estudio todavía no ha agregado este sitio web.',
    site_key_over: 'La clave de este sitio web ya no sirve. Avísale al estudio.',
    turned_off_here: 'El estudio ha desactivado esto para este sitio web.',
    not_in_try_out:
      'Esto es una prueba. Sus tarjetas son inventadas, y aquí no se puede usar ninguna cuenta real.',
    not_found: 'Ya no está ahí.',
    changed_meanwhile: 'Otra persona lo cambió mientras tanto. Míralo de nuevo y repítelo.',
    wrong_code: 'Ese no es el código correcto.',
    code_over: 'Ese código ya no sirve. Pide uno nuevo.',
    too_many_requests: 'Se intentó demasiadas veces. Inténtalo de nuevo en {minutes} min.',
    wrong_password: 'El correo o la contraseña no es correcta.',
    shown_once: 'Ya se hizo, y la respuesta se mostró una sola vez.',
    use_email_code: 'Esta vez entra con un código por correo.',
    already_there: 'Ya hay uno.',
    too_many_addresses: 'Ya tienes todos los correos que caben aquí. Quita uno primero.',
    address_taken:
      'Este correo es de otra ficha de aquí. Si también eres tú, pide al estudio que una las dos.',
    unknown_program: 'Este programa no dice quién es, o quiere enviarte a un lugar que no nombró.',
    two_currencies: 'Estos estudios tienen monedas distintas, así que no hay una suma. Elige uno.',
    last_owner: 'Alguien tiene que seguir siendo la persona dueña.',
    wrong_moment: 'Eso ya no corresponde, porque algo cambió desde entonces.',
    post_not_ready: 'La red todavía no aceptaría esta publicación.',
    daily_limit: 'La red no acepta más publicaciones en un día.',
    in_use: 'Todavía se usa, así que no se puede quitar.',
    cannot_join: 'Algo impide unirlas. Compáralas otra vez para ver qué es.',
    room_taken: 'La sala está ocupada el {day}.',
    instructor_taken: 'La persona que enseña no está libre a esa hora, el {day}.',
    time_taken: 'Esa hora ya no está libre.',
    someone_said_yes: 'Otra persona ya dijo que sí.',
    ask_first: 'Esta hora solo se puede pedir.',
    clock_change: 'El {day} cambia la hora, así que ese día no funciona este horario.',
    not_open: 'Está cancelado o ya terminó.',
    not_open_yet: 'Todavía no se puede reservar.',
    booking_closed: 'Ya es demasiado tarde para eso.',
    session_full: 'No quedan lugares.',
    no_usable_pass: 'No hay ningún pase que sirva para esto.',
    booked_elsewhere: 'Ya hay otra reserva a esa hora.',
    course_only: 'Es parte de un curso. Te apuntas al curso completo, no a una sola sesión.',
    already_joined: 'Ya está en este curso.',
    needs_second_person:
      'Los cambios de este interruptor necesitan dos personas. Una planea el cambio y otra lo aprueba.',
    not_live: 'Este estudio no recibe reservas ni pagos aquí por ahora.',
    unknown_discount: 'Este código no funciona aquí. Revisa cómo está escrito.',
    discount_over: 'Este código ya no funciona.',
    discount_used:
      'Este código ya se usó todas las veces que se puede. Una compra que empezaste y no terminaste cuenta por media hora.',
    only_new_clients:
      'Este código es para quienes vienen por primera vez y no son de la misma familia. No sirve para esta compra.',
    code_gives_nothing:
      'Aquí este código no descuenta nada. Quítalo, o guárdalo para una primera compra que cueste algo. No sirve para tarjetas de regalo.',
    discount_not_for_this:
      'Con este código no hay nada que pagar, así que sirve para una sola cosa a la vez y para ninguna membresía. Pregunta en el estudio.',
    unknown_gift_card:
      'Aquí no hay ninguna tarjeta de regalo con este código. Revisa cómo está escrito.',
    gift_card_over:
      'Esta tarjeta de regalo ya se usó, se devolvió, venció o está en pausa por su pago.',
    no_cards: 'Este estudio no acepta tarjetas aquí por ahora.',
    reader_at_work: 'Este lector todavía pide otra tarjeta.',
    does_not_fit: 'Lo que elegiste no paga este lugar, o el lugar no es tuyo.',
    pass_frozen: 'Este pase está congelado. Descongélalo primero.',
    no_marketing_email:
      'Este sitio todavía no tiene un servicio de correo para novedades y ofertas, así que no se envió nada.',
    no_postal_address:
      'Cada uno de estos correos tiene que decir dónde está el estudio. Agrega primero la dirección del estudio.',
    their_own_no: 'Esta persona dijo que no, así que solo ella puede volver a aceptar.',
    needs_review: 'Otra persona tiene que revisar esta tarea antes de terminarla.',
    already_set_up: 'Este estudio ya está configurado.',
    not_set_up: 'Este estudio todavía no está configurado.',
    unavailable: roto,
    service_unavailable: 'El otro servicio no respondió. Inténtalo de nuevo en un momento.',
    rights_not_given:
      'No se conectó nada, porque allí no se marcó la casilla de esta app. Empieza de nuevo y deja todas las casillas marcadas.',
    app_not_registered: 'Todavía nadie registró una app con ese proveedor para este estudio.',
    not_set_up_here: 'La cuenta de Cloudflare que hace falta todavía no está configurada aquí.',
    no_room_for_video:
      'Este video dura más de lo que todavía cabe. Hay espacio para {minutes} minutos. Quita algunos, o compra más espacio en Cloudflare.',
    studio_read_only: 'Las páginas del estudio solo se pueden leer por ahora.',
    studio_closed: 'Este estudio está cerrado por ahora.',
    moving: 'Este estudio se está mudando en este momento. Inténtalo de nuevo en unos minutos.',
    moved: 'Este estudio se mudó a {address}.',
    old_connection:
      'Este navegador es demasiado viejo para una conexión segura. Actualízalo e inténtalo de nuevo.',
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
    shared_address: 'Many people have pages at this address, so it cannot stand for you alone.',
  },
  {
    missing: 'Falta esto.',
    too_short: 'Es demasiado corto.',
    too_long: 'Es demasiado largo.',
    wrong_form: 'Esto no va aquí.',
    well_known: 'Demasiada gente usa esta. Elige otra.',
    taken: 'Ya hay otro con este nombre.',
    shared_address: 'Mucha gente tiene páginas en esta dirección, así que no puede ser solo tuya.',
  },
);
