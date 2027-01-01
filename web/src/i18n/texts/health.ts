import { both } from '../both.ts';

export const health = both(
  {
    title: 'System health',
    why: 'What runs in the background, and whether anything needs you.',
    allWell: 'All is well. There is nothing you need to do.',
    troubles: {
      backup_old:
        'The newest backup is older than it should be. Open Backups and make one now. If that fails too, look whether the storage at Cloudflare still works.',
      work_late:
        'Work that runs by itself has not run for more than a quarter of an hour. Look at Cloudflare whether this system is up and within its limits.',
      work_fails:
        'Work that runs by itself keeps failing. It tries again by itself. If this stays for an hour, send the names below to whoever looks after the system.',
      sending_stuck:
        'Messages, payments or changes at another service have been waiting for too long. They are listed below.',
      sending_failed:
        'Several messages, payments or changes at another service were given up today, or wait for someone. They are listed below.',
      database_fills:
        'The database is getting full. Nothing stops yet. Tell whoever looks after the system, so that there is time to make room.',
      work_held:
        'A backup was put back, and since then reminders, bills and older messages wait. Whoever put it back runs “npx openmind-host held” and says what becomes of them.',
      ledger_late:
        'Changes do not reach the copy that is kept with another company. Nothing is lost: they wait here and are sent as soon as it answers. If this lasts, tell whoever looks after the system.',
      ledger_copy_late:
        'The copy with another company gets every change, but no new full copy. If it never had one, nothing could be brought back from there yet. Look whether the nightly backups go well.',
      ledger_unproven:
        'The weekly check of the copy with another company did not end well, has not ended for two weeks, or what it replaced could not be cleared. Or an uploaded file, such as a picture, could not be copied or is gone. Bookings go on and the backups here are not touched. “npx openmind-host doctor” says what to do.',
      ledger_off:
        'Changes are no longer copied to another company: the settings for it were taken away or can’t be right. “npx openmind-host doctor” says what is missing.',
    },
    facts: {
      backup: 'Newest backup',
      ledger: 'Copy with another company, newest part',
      waits: 'Waiting to be sent',
      failed: 'Not sent today',
      database: 'Database',
    },
    noBackup: 'none yet',
    waiting: (count: number, minutes: number) =>
      minutes === 0 ? `${count}` : `${count}, the oldest for ${minutes} min`,
    full: (size: string, percent: number) => `${size}, ${percent}% full`,
    unsentTitle: 'What was not sent',
    kinds: {
      cards: 'Payments, refunds and saved cards',
      mail: 'Emails',
      texts: 'Text messages',
      marketing: 'Emails with news and offers',
      apps: 'Changes for connected apps',
      websites: 'News for your website',
      others: 'Files, videos and other work',
    },
    givenUp: (count: number, at: string) => `${count} not sent, last tried on ${at}`,
    stillTried: (count: number) => `${count} late, and still tried`,
    look: 'Look at the settings for this',
    workTitle: 'Background work that is not well',
    late: (minutes: number) => `${minutes} min late`,
    failedTimes: (times: number) =>
      times === 1 ? 'failed the last time' : `failed the last ${times} times`,
  },
  {
    title: 'Estado del sistema',
    why: 'Lo que corre por detrás, y si algo te necesita.',
    allWell: 'Todo está bien. No tienes que hacer nada.',
    troubles: {
      backup_old:
        'La copia de seguridad más nueva es más vieja de lo debido. Abre Copias de seguridad y haz una ahora. Si también falla, mira si el almacenamiento en Cloudflare todavía funciona.',
      work_late:
        'El trabajo que corre solo lleva más de un cuarto de hora sin correr. Mira en Cloudflare si este sistema está en marcha y dentro de sus límites.',
      work_fails:
        'El trabajo que corre solo falla una y otra vez. Se intenta de nuevo sin que hagas nada. Si sigue así una hora, manda los nombres de abajo a quien cuida el sistema.',
      sending_stuck:
        'Hay mensajes, pagos o cambios en otro servicio que esperan desde hace demasiado. Están en la lista de abajo.',
      sending_failed:
        'Hoy se abandonaron varios mensajes, pagos o cambios en otro servicio, o esperan a alguien. Están en la lista de abajo.',
      database_fills:
        'La base de datos se está llenando. Todavía no se detiene nada. Avisa a quien cuida el sistema, para que haya tiempo de hacer espacio.',
      work_held:
        'Se restauró una copia de seguridad, y desde entonces los recordatorios, las cuentas y los mensajes de antes esperan. Quien la restauró usa «npx openmind-host held» y decide qué pasa con ellos.',
      ledger_late:
        'Los cambios no llegan a la copia que se guarda en otra empresa. No se pierde nada: esperan aquí y se envían en cuanto responda. Si dura, avisa a quien cuida el sistema.',
      ledger_copy_late:
        'La copia en otra empresa recibe todos los cambios, pero ninguna copia completa nueva. Si nunca tuvo una, todavía no se podría recuperar nada desde allí. Mira si las copias de seguridad de cada noche van bien.',
      ledger_unproven:
        'La comprobación semanal de la copia en otra empresa no terminó bien, lleva dos semanas sin terminar, o no se pudo borrar lo que reemplazó. O un archivo subido, como una foto, no se pudo copiar o se perdió. Las reservas siguen y las copias de seguridad de aquí están intactas. «npx openmind-host doctor» dice qué hacer.',
      ledger_off:
        'Los cambios ya no se copian a otra empresa: los ajustes para ello se quitaron o no pueden ser correctos. «npx openmind-host doctor» dice qué falta.',
    },
    facts: {
      backup: 'Copia más nueva',
      ledger: 'Copia en otra empresa, parte más nueva',
      waits: 'En espera de enviarse',
      failed: 'Sin enviar hoy',
      database: 'Base de datos',
    },
    noBackup: 'todavía ninguna',
    waiting: (count, minutes) =>
      minutes === 0 ? `${count}` : `${count}, lo más viejo desde hace ${minutes} min`,
    full: (size, percent) => `${size}, ${percent}% llena`,
    unsentTitle: 'Lo que no se envió',
    kinds: {
      cards: 'Pagos, reembolsos y tarjetas guardadas',
      mail: 'Correos',
      texts: 'Mensajes de texto',
      marketing: 'Correos con novedades y ofertas',
      apps: 'Cambios para apps conectadas',
      websites: 'Avisos para tu sitio web',
      others: 'Archivos, videos y otro trabajo',
    },
    givenUp: (count, at) => `${count} sin enviar, último intento el ${at}`,
    stillTried: (count) => `${count} con retraso, y se sigue intentando`,
    look: 'Mira los ajustes para esto',
    workTitle: 'Trabajo por detrás que no va bien',
    late: (minutes) => `${minutes} min de retraso`,
    failedTimes: (times) =>
      times === 1 ? 'falló la última vez' : `falló las últimas ${times} veces`,
  },
);
