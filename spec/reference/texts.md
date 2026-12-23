# Texts

## Purpose

The exact texts that more than one part of `ornis` shows, in both languages (ENG-1.9, EXP-4.3). A
text that is not here or in a behavior file is a `spec-defect`, never written in code. Words between
braces are filled by the program; the quotes are not part of the text. Every key is stable.

## Depends on

[`../behavior/experience.md`](../behavior/experience.md) (EXP-3, EXP-4),
[`../behavior/notices.md`](../behavior/notices.md) (NTC),
[`../behavior/processes.md`](../behavior/processes.md) (PRC),
[`../behavior/console.md`](../behavior/console.md) (ADM-7), [`configuration.md`](configuration.md)
(CFG-1).

## Errors and outcomes

An error has the keys `<key>.happened` and `<key>.next`; its code is shown beside the text. Several
invalid keys give one text for each, in the order of CFG-1.1.

| Key | Code | English | Spanish |
|---|---|---|---|
| `error.configuration.unknown-key.happened` | `ORN_CFG_INVALID` | "The file {file} has a key that does not exist: {key}." | "El archivo {file} tiene una clave que no existe: {key}." |
| `error.configuration.unknown-key.next` | | "Remove the key or correct its name, and start again." | "Elimine la clave o corrija su nombre, e inicie de nuevo." |
| `error.configuration.invalid-value.happened` | `ORN_CFG_INVALID` | "The key {key} of the file {file} has a value that is not valid." | "La clave {key} del archivo {file} tiene un valor que no es válido." |
| `error.configuration.invalid-value.next` | | "Correct the value of the key, and start again." | "Corrija el valor de la clave, e inicie de nuevo." |
| `error.configuration.format.happened` | `ORN_CFG_INVALID` | "The file {file} is not valid TOML at line {line}." | "El archivo {file} no es TOML válido en la línea {line}." |
| `error.configuration.format.next` | | "Correct that line, and start again." | "Corrija esa línea, e inicie de nuevo." |
| `error.configuration.unreadable.happened` | `ORN_CFG_INVALID` | "The file {file} cannot be read." | "No se puede leer el archivo {file}." |
| `error.configuration.unreadable.next` | | "Check that the file exists and that the account of ornis can read it, and start again." | "Compruebe que el archivo existe y que la cuenta de ornis puede leerlo, e inicie de nuevo." |
| `error.state.unusable.happened` | `ORN_PRC_STATE_UNUSABLE` | "The state folder {folder} cannot be used." | "No se puede usar la carpeta de estado {folder}." |
| `error.state.unusable.next` | | "Check that the folder exists, that its disk has free space and that the account of ornis can write in it, and start again." | "Compruebe que la carpeta existe, que su disco tiene espacio libre y que la cuenta de ornis puede escribir en ella, e inicie de nuevo." |
| `error.state.unknown.happened` | `ORN_PRC_STATE_UNKNOWN` | "The file {file} of the state folder is damaged or was written by another version of ornis." | "El archivo {file} de la carpeta de estado está dañado o lo escribió otra versión de ornis." |
| `error.state.unknown.next` | | "Install the version of ornis that wrote it, or restore a backup, and start again." | "Instale la versión de ornis que lo escribió, o restaure una copia de seguridad, e inicie de nuevo." |
| `error.already-running.happened` | `ORN_PRC_ALREADY_RUNNING` | "Another ornis is already using the state folder {folder}." | "Otro ornis ya está usando la carpeta de estado {folder}." |
| `error.already-running.next` | | "Use the one that is running, or stop it before starting this one." | "Use el que está en marcha, o deténgalo antes de iniciar este." |
| `error.busy.happened` | `ORN_ADM_BUSY` | "Another task is running: {task}. Expected end: {time}." | "Hay otra tarea en curso: {task}. Fin previsto: {time}." |
| `error.busy.next` | | "Wait until it ends, and try again." | "Espere a que termine e inténtelo de nuevo." |
| `error.passkey-not-created.happened` | | "The passkey was not created." | "La llave de acceso no se creó." |
| `error.passkey-not-created.next` | | "Try again and accept when the device asks." | "Inténtelo de nuevo y acepte cuando el dispositivo pregunte." |
| `error.recovery-key-group.happened` | | "That is not group {number} of the recovery key." | "Ese no es el grupo {number} de la clave de recuperación." |
| `error.recovery-key-group.next` | | "Look at the sheet and type the group again." | "Mire la hoja y escriba el grupo de nuevo." |
| `state.works` | | "Works" | "Funciona" |
| `state.attention` | | "Needs attention" | "Requiere atención" |
| `state.down` | | "Does not answer" | "No responde" |
| `task.finished` | | "The task {task} was interrupted and is now finished." | "La tarea {task} se interrumpió y ya está terminada." |
| `task.undone` | | "The task {task} was interrupted and undone. Nothing changed." | "La tarea {task} se interrumpió y se deshizo. Nada cambió." |
| `task.unsettled.happened` | | "The task {task} could not be undone completely." | "La tarea {task} no se pudo deshacer por completo." |
| `task.unsettled.next` | | "Restart the computer to try again. The services that the task stopped stay stopped until it is undone." | "Reinicie la computadora para intentarlo de nuevo. Los servicios que la tarea detuvo siguen detenidos hasta que se deshaga." |
| `task.no-room.happened` | the code of the task | "There is not enough disk space: {needed} are needed and {free} are free." | "No hay suficiente espacio en el disco: se necesitan {needed} y hay {free} libres." |
| `task.no-room.next` | | "Free some space on the disk, and try again." | "Libere espacio en el disco e inténtelo de nuevo." |
| `task.wait` | | "Do not use Ornis until this ends." | "No use Ornis hasta que esto termine." |

## Notices

`Place` is the stable identifier of where the button of the notice leads (NTC-1.3); the console gives
each its address.

| Key | Severity | Place | English | Spanish |
|---|---|---|---|---|
| `notice.backup-failed` | severe | `backups` | "The backup failed." | "La copia de seguridad falló." |
| `notice.restore-test-failed` | severe | `backups` | "The restore test of the backup failed." | "La prueba de restauración de la copia de seguridad falló." |
| `notice.rescue-used` | severe | `people` | "The rescue was used on this installation." | "Se usó el rescate en esta instalación." |
| `notice.no-administrator` | severe | `people` | "No administrator can sign in." | "Ningún administrador puede iniciar sesión." |
| `notice.certificate-ending` | severe | `address` | "The certificate of {name} ends in less than 7 days." | "El certificado de {name} termina en menos de 7 días." |
| `notice.row-withdrawn` | severe | `versions` | "The installed version was withdrawn." | "La versión instalada fue retirada." |
| `notice.name-taken` | severe | `address` | "Another device uses the name {name}." | "Otro dispositivo usa el nombre {name}." |
| `notice.port-taken` | severe | `address` | "Another program uses the port {port}." | "Otro programa usa el puerto {port}." |
| `notice.disk-almost-full` | severe | `disk` | "The disk of {folder} has less than 2 GB free." | "El disco de {folder} tiene menos de 2 GB libres." |
| `notice.clock-moved` | severe | `clock` | "The clock of this computer is wrong by more than 5 minutes." | "El reloj de esta computadora tiene un error de más de 5 minutos." |
| `notice.second-passkey` | attention | `account` | "Register a second passkey." | "Registre una segunda llave de acceso." |
| `notice.second-administrator` | attention | `people` | "Name a second administrator." | "Nombre a un segundo administrador." |
| `notice.outside-copy` | attention | `seals` | "Choose an outside copy of the seals." | "Elija una copia externa de los sellos." |
| `notice.certificate-last-third` | attention | `address` | "The certificate of {name} was not renewed yet." | "El certificado de {name} todavía no se renovó." |
| `notice.backup-room-low` | attention | `backups` | "The backup folder is running out of space." | "La carpeta de copias de seguridad se está quedando sin espacio." |
| `notice.disk-low` | attention | `disk` | "The disk of {folder} is running out of space." | "El disco de {folder} se está quedando sin espacio." |
| `notice.no-device` | attention | `devices` | "No other device has arrived yet." | "Todavía no llegó ningún otro dispositivo." |
| `notice.no-version-check` | attention | `versions` | "The versions were not checked for 14 days." | "Hace 14 días que no se comprueban las versiones." |
| `notice.memory-near-limit` | attention | `services` | "The service {service} is near its memory limit." | "El servicio {service} está cerca de su límite de memoria." |
| `notice.upgrade-available` | attention | `versions` | "A later version is available." | "Hay una versión posterior disponible." |
| `notice.review-administrators` | attention | `people` | "Review who is an administrator." | "Revise quién es administrador." |
| `notice.backup-missed` | attention | `backups` | "A backup was missed because the computer was off or asleep. The next one: {time}." | "No se hizo una copia de seguridad porque la computadora estaba apagada o suspendida. La próxima: {time}." |
| `notice.record-altered` | severe | `record` | "The record of ornis was changed outside ornis. The first entry that fails is {entry}." | "El registro de ornis se modificó fuera de ornis. La primera entrada que falla es la {entry}." |
| `notice.roles-differ` | severe | `people` | "The permissions of {name} were changed outside ornis." | "Los permisos de {name} se modificaron fuera de ornis." |
| `notice.local-call-taken` | severe | `services` | "Another program is answering in place of a part of ornis. Nothing was sent to it." | "Otro programa responde en lugar de una parte de ornis. No se le envió nada." |
| `notice.backup-folder-absent` | severe | `backups` | "The backup folder {folder} cannot be reached. Connect the disk or choose another folder." | "No se puede acceder a la carpeta de copias de seguridad {folder}. Conecte el disco o elija otra carpeta." |

## Log messages

The `message` of a log line (DLV-7.4) is always the English text, whatever the language of the
person, so that a diagnostic report reads the same everywhere.

| Key | English |
|---|---|
| `log.started` | ornis started |
| `log.stopped` | ornis stopped |
| `log.step` | step {step} of the task: {phase} |
| `log.task-ended` | the task ended: {outcome} |
