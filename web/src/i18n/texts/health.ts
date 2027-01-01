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
        'Messages, payments or changes at another service have been waiting for too long. Open Connected apps and Payments to see which service does not answer.',
      sending_failed:
        'Several messages, payments or changes at another service were given up today, or wait for someone to decide. Open Connected apps and Payments to see what needs you.',
      database_fills:
        'The database is getting full. Nothing stops yet. Tell whoever looks after the system, so that there is time to make room.',
      work_held:
        'A backup was put back, and since then reminders, bills and older messages wait. Whoever put it back runs “npx openmind-host held” and says what becomes of them.',
    },
    facts: {
      backup: 'Newest backup',
      waits: 'Waiting to be sent',
      failed: 'Not sent today',
      database: 'Database',
    },
    noBackup: 'none yet',
    waiting: (count: number, minutes: number) =>
      minutes === 0 ? `${count}` : `${count}, the oldest for ${minutes} min`,
    full: (size: string, percent: number) => `${size}, ${percent}% full`,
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
        'Hay mensajes, pagos o cambios en otro servicio que esperan desde hace demasiado. Abre Apps conectadas y Pagos para ver qué servicio no responde.',
      sending_failed:
        'Hoy se abandonaron varios mensajes, pagos o cambios en otro servicio, o esperan a que alguien decida. Abre Apps conectadas y Pagos para ver qué te necesita.',
      database_fills:
        'La base de datos se está llenando. Todavía no se detiene nada. Avisa a quien cuida el sistema, para que haya tiempo de hacer espacio.',
      work_held:
        'Se restauró una copia de seguridad, y desde entonces los recordatorios, las cuentas y los mensajes de antes esperan. Quien la restauró usa «npx openmind-host held» y decide qué pasa con ellos.',
    },
    facts: {
      backup: 'Copia más nueva',
      waits: 'En espera de enviarse',
      failed: 'Sin enviar hoy',
      database: 'Base de datos',
    },
    noBackup: 'todavía ninguna',
    waiting: (count, minutes) =>
      minutes === 0 ? `${count}` : `${count}, lo más viejo desde hace ${minutes} min`,
    full: (size, percent) => `${size}, ${percent}% llena`,
    workTitle: 'Trabajo por detrás que no va bien',
    late: (minutes) => `${minutes} min de retraso`,
    failedTimes: (times) =>
      times === 1 ? 'falló la última vez' : `falló las últimas ${times} veces`,
  },
);
