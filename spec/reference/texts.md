# Texts

## Purpose

The exact texts that more than one part of `ornis` shows, in both languages (ENG-1.9, EXP-4.3). A
text that is not here, in a behavior file or in an approved sketch (EXP-7.5) is a `spec-defect`, never written in code. Words between
braces are filled by the program; the quotes are not part of the text. Every key is stable.

## Depends on

[`../behavior/experience.md`](../behavior/experience.md) (EXP-3, EXP-4),
[`../behavior/notices.md`](../behavior/notices.md) (NTC),
[`../behavior/processes.md`](../behavior/processes.md) (PRC),
[`../behavior/console.md`](../behavior/console.md) (ADM-7), [`configuration.md`](configuration.md)
(CFG-1), [`../behavior/upgrade.md`](../behavior/upgrade.md) (UPG), [`../behavior/installer.md`](../behavior/installer.md) (INS).

## Errors and outcomes

An error has the keys `<key>.happened` and `<key>.next`; its code is shown beside the text. `{service}` is the name that a person knows, such as Ceyx.
`{meaning}` is what the release sheet of the module says of that exit code, in its own words and in quotation marks, because it is in English. Several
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
| `error.service-down.happened` | `ORN_PRC_SERVICE_DOWN` | "{service} has not answered since {time}. {cause}" | "{service} no responde desde {time}. {cause}" |
| `error.service-down.next` | | "Start it again. If it still does not answer, create the diagnostic report and send it to whoever helps you." | "Inícielo de nuevo. Si sigue sin responder, cree el informe de diagnóstico y envíelo a quien le ayuda." |
| `error.service-down.cause.ended` | | "It ended with the code {code}: \"{meaning}\"." | "Terminó con el código {code}: «{meaning}»." |
| `error.service-down.cause.silent` | | "It is running, but does not answer." | "Está en marcha, pero no responde." |
| `error.service-down.cause.unknown` | | "The cause is not known." | "No se conoce la causa." |
| `error.install.unverified.happened` | `ORN_INS_UNVERIFIED` | "The file {file} is damaged or is not from Ornis. Nothing was installed." | "El archivo {file} está dañado o no es de Ornis. No se instaló nada." |
| `error.install.unverified.next` | | "Download the installer again from the page of Ornis, and start it." | "Descargue de nuevo el instalador de la página de Ornis e inícielo." |
| `error.install.folder-taken.happened` | `ORN_INS_FOLDER_TAKEN` | "The folder {folder} was already there and Ornis did not make it. Nothing was installed." | "La carpeta {folder} ya existía y no la creó Ornis. No se instaló nada." |
| `error.install.folder-taken.next` | | "Look at what it holds, move it to another place, and start the installer again." | "Revise lo que contiene, muévala a otro lugar e inicie el instalador de nuevo." |
| `error.folder-refused.happened` | `ORN_PRC_FOLDER_REFUSED` | "The folder {folder} cannot be used for backups." | "No se puede usar la carpeta {folder} para las copias de seguridad." |
| `error.folder-refused.next` | | "Choose a normal folder of a disk: not a link, the start of the system disk, nor a folder of the system or of Ornis." | "Elija una carpeta normal de un disco: no un enlace, ni el inicio del disco del sistema, ni una carpeta del sistema o de Ornis." |
| `error.folder-refused.next.no-owners` | | "This disk does not keep who owns each file, and here that is needed. Choose a disk with the format NTFS on Windows, or ext4 on Linux." | "Este disco no guarda de quién es cada archivo, y aquí eso hace falta. Elija un disco con el formato NTFS en Windows, o ext4 en Linux." |
| `error.folder-refused.next.fat32` | | "This disk has the format FAT32, which cannot hold a file of 4 GB or more. Choose a disk with the format NTFS. Changing the format of a disk deletes everything on it." | "Este disco tiene el formato FAT32, que no admite archivos de 4 GB o más. Elija un disco con el formato NTFS. Cambiar el formato de un disco borra todo lo que contiene." |
| `error.folder-refused.next.not-mounted-at-start` | | "This disk is only available while someone is signed in to this computer. Ask whoever manages it to have the disk mounted at every start, or choose another disk." | "Este disco solo está disponible mientras alguien tiene la sesión iniciada en esta computadora. Pida a quien la administra que el disco se monte en cada inicio, o elija otro disco." |
| `folder.no-owners` | | "On this disk, any program of this computer could delete the backups. Nobody can read them or change them without Ornis noticing. A disk with the format NTFS protects them better." | "En este disco, cualquier programa de esta computadora podría borrar las copias de seguridad. Nadie puede leerlas ni cambiarlas sin que Ornis lo note. Un disco con el formato NTFS las protege mejor." |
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
| `error.upgrade.unverified.happened` | `ORN_UPG_UNVERIFIED` | "The file {file} is damaged or is not from Ornis. Nothing changed." | "El archivo {file} está dañado o no es de Ornis. Nada cambió." |
| `error.upgrade.unverified.next` | | "Download it again from the page of Ornis, and try again." | "Descárguelo de nuevo de la página de Ornis e inténtelo otra vez." |
| `error.upgrade.table-older.happened` | `ORN_UPG_TABLE_OLDER` | "That file is older than what this installation already knows. Nothing changed." | "Ese archivo es más antiguo que lo que esta instalación ya conoce. Nada cambió." |
| `error.upgrade.table-older.next` | | "Download the latest file from the page of Ornis." | "Descargue el archivo más reciente de la página de Ornis." |
| `error.upgrade.failed.happened` | `ORN_UPG_FAILED` | "The update could not be completed. Ornis works again with the version from before, and nothing was lost." | "La actualización no se pudo completar. Ornis funciona de nuevo con la versión anterior y no se perdió nada." |
| `error.upgrade.failed.next` | | "Create the diagnostic report and send it to whoever helps you. It stopped at {service}, step {step}." | "Cree el informe de diagnóstico y envíelo a quien le ayuda. Se detuvo en {service}, paso {step}." |
| `error.upgrade.ornis-failed.happened` | `ORN_UPG_ORNIS_FAILED` | "The new version did not start. Ornis works again with the version from before, and nothing was lost." | "La versión nueva no arrancó. Ornis funciona de nuevo con la versión anterior y no se perdió nada." |
| `error.upgrade.ornis-failed.next` | | "Create the diagnostic report and send it to whoever helps you." | "Cree el informe de diagnóstico y envíelo a quien le ayuda." |
| `error.upgrade.no-path.happened` | `ORN_UPG_NO_PATH` | "This installation cannot go directly to the version {row}. Nothing changed." | "Esta instalación no puede pasar directamente a la versión {row}. Nada cambió." |
| `error.upgrade.no-path.next` | | "Choose another version of the list." | "Elija otra versión de la lista." |
| `error.upgrade.rows-missing.happened` | `ORN_UPG_ROWS_MISSING` | "More files are needed to reach the version {row}. Nothing changed." | "Faltan archivos para llegar a la versión {row}. Nada cambió." |
| `error.upgrade.rows-missing.next` | | "Download these files and load them too: {files}." | "Descargue estos archivos y cárguelos también: {files}." |
| `error.platform.happened` | `ORN_INS_PLATFORM_UNSUPPORTED` | "This version of Ornis does not work on this type of computer ({platform}). Nothing changed." | "Esta versión de Ornis no funciona en este tipo de computadora ({platform}). Nada cambió." |
| `error.platform.next` | | "Use one of the computers that the download page lists." | "Use una de las computadoras que indica la página de descarga." |
| `error.ornis-absent.happened` | `ORN_INS_ORNIS_ABSENT` | "Ornis does not answer, so it was not updated. Nothing changed." | "Ornis no responde, así que no se actualizó. Nada cambió." |
| `error.ornis-absent.next` | | "Restart the computer and run the installer again. If it happens again, run: ornis rescue." | "Reinicie la computadora y ejecute el instalador de nuevo. Si vuelve a pasar, ejecute: ornis rescue." |
| `error.backup-row.happened` | `ORN_BKP_ROW_UNKNOWN` | "This backup was made with the version {row}, which this one cannot restore. Nothing changed." | "Esta copia de seguridad se hizo con la versión {row}, y esta no puede restaurarla. Nada cambió." |
| `error.backup-row.next` | | "Install the version {row} on an empty computer and restore the backup there. Then update that installation." | "Instale la versión {row} en una computadora vacía y restaure allí la copia. Después actualice esa instalación." |
| `error.backup-address.happened` | `ORN_BKP_ADDRESS_UNSUPPORTED` | "This backup uses an address that works only inside an office, and a server needs an own domain. Nothing changed." | "Esta copia de seguridad usa una dirección que solo funciona dentro de una oficina, y un servidor necesita un dominio propio. Nada cambió." |
| `error.backup-address.next` | | "In the office installation, change the address to an own domain. Then make a new backup and restore it here." | "En la instalación de la oficina, cambie la dirección a un dominio propio. Después haga una copia nueva y restáurela aquí." |
| `error.engine.absent.happened` | `ORN_INS_ENGINE_UNSUPPORTED` | "No container engine was found." | "No se encontró un motor de contenedores." |
| `error.engine.absent.next` | | "Install {engine} as the guide shows, and start the installer again." | "Instale {engine} como muestra la guía e inicie el instalador de nuevo." |
| `error.engine.old.happened` | `ORN_INS_ENGINE_UNSUPPORTED` | "The version {version} of {engine} is too old." | "La versión {version} de {engine} es demasiado antigua." |
| `error.engine.old.next` | | "Install the version {needed} or a later one, and start the installer again." | "Instale la versión {needed} o una posterior e inicie el instalador de nuevo." |
| `error.engine.desktop.happened` | `ORN_INS_ENGINE_UNSUPPORTED` | "Docker Desktop is not made for servers." | "Docker Desktop no es para servidores." |
| `error.engine.desktop.next` | | "Install Docker Engine or Podman as the guide shows, and start the installer again." | "Instale Docker Engine o Podman como muestra la guía e inicie el instalador de nuevo." |
| `error.engine.compose.happened` | `ORN_INS_ENGINE_UNSUPPORTED` | "The Compose part of {engine} is missing." | "Falta la parte Compose de {engine}." |
| `error.engine.compose.next` | | "Install it as the guide shows, and start the installer again." | "Instálela como muestra la guía e inicie el instalador de nuevo." |
| `error.engine.cgroup.happened` | `ORN_INS_ENGINE_UNSUPPORTED` | "This system limits the memory of the services in an old way (cgroup v1)." | "Este sistema limita la memoria de los servicios de una forma antigua (cgroup v1)." |
| `error.engine.cgroup.next` | | "Turn on cgroup v2 as the guide shows, restart the computer and start the installer again." | "Active cgroup v2 como muestra la guía, reinicie la computadora e inicie el instalador de nuevo." |
| `error.engine.identifiers.happened` | `ORN_INS_ENGINE_UNSUPPORTED` | "The system has no user numbers reserved for the containers." | "El sistema no tiene números de usuario reservados para los contenedores." |
| `error.engine.identifiers.next` | | "Reserve them as the guide shows, and start the installer again." | "Resérvelos como muestra la guía e inicie el instalador de nuevo." |
| `error.engine.image-store.happened` | `ORN_INS_ENGINE_UNSUPPORTED` | "Docker keeps its images in an old way that Ornis cannot check." | "Docker guarda sus imágenes de una forma antigua que Ornis no puede comprobar." |
| `error.engine.image-store.next` | | "Turn on the containerd image store as the guide shows, and start the installer again." | "Active el almacén de imágenes de containerd como muestra la guía e inicie el instalador de nuevo." |
| `upgrade.pause` | | "Ornis will stop for about {minutes} minutes. A backup is made first." | "Ornis se detendrá unos {minutes} minutos. Antes se hace una copia de seguridad." |
| `upgrade.nobody-warned` | | "Warn the others yourself: Ornis has no mail server and will not warn anyone." | "Avise usted a los demás: Ornis no tiene servidor de correo y no avisará a nadie." |
| `upgrade.not-warned` | | "Warn those without a mail address in Ornis yourself: {count}." | "Avise usted a quienes no tienen dirección de correo en Ornis: {count}." |
| `upgrade.only-administrators` | | "Warn the others yourself: only the administrators receive a mail." | "Avise usted a los demás: solo los administradores reciben un correo." |
| `upgrade.applied-at-night` | | "Ornis was updated last night to the version {row}. You have nothing to do." | "Anoche Ornis se actualizó a la versión {row}. No tiene que hacer nada." |
| `upgrade.mail.subject` | | "Ornis will stop at {time}" | "Ornis se detendrá a las {time}" |
| `upgrade.mail.body` | | "Save your work before {time}. Ornis will stop for about {minutes} minutes to update, and then you can go on." | "Guarde su trabajo antes de las {time}. Ornis se detendrá unos {minutes} minutos para actualizarse y después podrá continuar." |
| `return.programs` | | "Nothing is lost: only the version changes, from {old} to {new}." | "No se pierde nada: solo cambia la versión, de {old} a {new}." |
| `return.restore` | | "Everything done after {time} will be lost. Ornis goes back to that moment, with the version {new}." | "Se perderá todo lo hecho después de {time}. Ornis vuelve a ese momento, con la versión {new}." |
| `return.withdrawn` | | "The version {new} was withdrawn because of a security fault: {advisory}. Go back only if you cannot wait." | "La versión {new} se retiró por un fallo de seguridad: {advisory}. Vuelva a ella solo si no puede esperar." |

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
| `notice.upgrade-failed` | severe | `versions` | "Update Ornis yourself when you can. Last night it could not, and the version from before is working." | "Actualice Ornis usted cuando pueda. Anoche no se pudo, y la versión anterior está funcionando." |
| `notice.engine-unsupported` | severe | `services` | "Update {engine}. Ornis does not support the version {version}." | "Actualice {engine}. Ornis no admite la versión {version}." |
| `notice.compose-changed` | attention | `services` | "Change the services only from this console. The Compose file was changed by hand and was made again." | "Cambie los servicios solo desde esta consola. El archivo de Compose se modificó a mano y se creó de nuevo." |

## Log messages

The `message` of a log line (DLV-7.4) is always the English text, whatever the language of the
person, so that a diagnostic report reads the same everywhere.

| Key | English |
|---|---|
| `log.started` | ornis started |
| `log.stopped` | ornis stopped |
| `log.step` | step {step} of the task: {phase} |
| `log.task-ended` | the task ended: {outcome} |
| `log.operation` | operation {operation}: {outcome} |
| `log.service-held` | the service {service} is held and did not start |
| `log.lines-lost` | {count} lines of the service {service} were lost |
