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

`{action}` in a mail or a notice is the text `console.record.…` of that action, and the catalog of `ornis` has those texts too.
The page of a link shows the same for both codes of a link: only support reads which one it was.
An error has the keys `<key>.happened` and `<key>.next`; its code is shown beside the text. `{service}` is the name that a person knows, such as Ceyx.
`{meaning}` is what the release sheet of the module says of that exit code, in its own words and in quotation marks, because it is in English. Several
invalid keys give one text for each, in the order of CFG-1.1.

| Key | Code | English | Spanish |
|---|---|---|---|
| `error.configuration.key-unknown.happened` | `ORN_CFG_INVALID` | "Line {line} of the file {file} has a key that does not exist: {key}." | "La línea {line} del archivo {file} tiene una clave que no existe: {key}." |
| `error.configuration.key-unknown.next` | | "Write one of these in its place, or remove it, and start again: {keys}" | "Escriba una de estas en su lugar, o elimínela, e inicie de nuevo: {keys}" |
| `error.configuration.value-invalid.happened` | `ORN_CFG_INVALID` | "Line {line} of the file {file} has a value that is not valid for the key {key}." | "La línea {line} del archivo {file} tiene un valor que no es válido para la clave {key}." |
| `error.configuration.value-invalid.next` | | "Write it in this form, and start again: {forms}" | "Escríbalo de esta forma, e inicie de nuevo: {forms}" |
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
| `error.service-down.cause.clock` | | "The clock of this computer went back. Set the right date and time, and the service starts by itself." | "El reloj de esta computadora se atrasó. Ponga la fecha y la hora correctas y el servicio arrancará solo." |
| `error.service-down.cause.unknown` | | "The cause is not known." | "No se conoce la causa." |
| `service.provider-starting` | | "The sign-in is starting. After a power cut it can take two minutes." | "El inicio de sesión se está poniendo en marcha. Después de un corte de luz puede tardar dos minutos." |
| `error.install.unverified.happened` | `ORN_INS_UNVERIFIED` | "The file {file} is damaged or is not from Ornis. Nothing was installed." | "El archivo {file} está dañado o no es de Ornis. No se instaló nada." |
| `error.install.unverified.next` | | "Download the installer again from the page of Ornis, and start it." | "Descargue de nuevo el instalador de la página de Ornis e inícielo." |
| `error.install.folder-taken.happened` | `ORN_INS_FOLDER_TAKEN` | "The folder {folder} was already there and Ornis did not make it. Nothing was installed." | "La carpeta {folder} ya existía y no la creó Ornis. No se instaló nada." |
| `error.install.folder-taken.next` | | "Look at what it holds, move it to another place, and start the installer again." | "Revise lo que contiene, muévala a otro lugar e inicie el instalador de nuevo." |
| `error.install.port-in-use.happened` | `ORN_INS_PORT_IN_USE` | "The program {program} uses the port {port}, which Ornis needs. Nothing was installed." | "El programa {program} usa el puerto {port}, que Ornis necesita. No se instaló nada." |
| `error.install.port-in-use.next` | | "Close or uninstall that program, or change its port, and start the installer again." | "Cierre o desinstale ese programa, o cambie su puerto, e inicie el instalador de nuevo." |
| `error.install.port-in-use-unknown.happened` | `ORN_INS_PORT_IN_USE` | "Another program uses the port {port}, which Ornis needs. Nothing was installed." | "Otro programa usa el puerto {port}, que Ornis necesita. No se instaló nada." |
| `error.install.port-in-use-unknown.next` | | "Close the programs that you do not need, and start the installer again." | "Cierre los programas que no necesite e inicie el instalador de nuevo." |
| `error.install.space.happened` | `ORN_INS_SPACE` | "There is not enough disk space: {needed} are needed and {free} are free. Nothing was installed." | "No hay suficiente espacio en el disco: se necesitan {needed} y hay {free} libres. No se instaló nada." |
| `error.install.space.next` | | "Free some space on the disk, and start the installer again." | "Libere espacio en el disco e inicie el instalador de nuevo." |
| `error.install.system-version.happened` | `ORN_INS_SYSTEM_VERSION` | "Ornis needs {needed} or later, and this computer has {found}. Nothing was installed." | "Ornis necesita {needed} o posterior, y esta computadora tiene {found}. No se instaló nada." |
| `error.install.system-version.next` | | "Update the system, or use another computer, and start the installer again." | "Actualice el sistema, o use otra computadora, e inicie el instalador de nuevo." |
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
| `error.recovery-key-other.happened` | `ORN_BKP_KEY_WRONG` | "That is not the recovery key in use. Nothing changed." | "Esa no es la clave de recuperación en uso. Nada cambió." |
| `error.recovery-key-other.next` | | "Look for the latest sheet and scan or type its key. If you do not have it, choose \"I have lost the key\"." | "Busque la hoja más reciente y escanee o escriba su clave. Si no la tiene, elija \"Perdí la clave\"." |
| `error.recovery-key-not-allowed.happened` | | "Nobody allowed a new recovery key on the computer of Ornis, or the 15 minutes ended. Nothing changed." | "Nadie permitió una clave de recuperación nueva en la computadora de Ornis, o ya pasaron los 15 minutos. Nada cambió." |
| `error.recovery-key-not-allowed.next` | | "Do that step on the computer of Ornis again, and then create the key here." | "Repita ese paso en la computadora de Ornis y después cree la clave aquí." |
| `error.last-administrator.happened` | `ORN_ACS_LAST_ADMINISTRATOR` | "Only {name} manages Ornis and can sign in. Nothing changed." | "Solo {name} administra Ornis y puede entrar. Nada cambió." |
| `error.last-administrator.next` | | "Name another administrator first, and try again." | "Nombre antes a otra persona como administradora e inténtelo de nuevo." |
| `error.confirmation-required.happened` | `ORN_ACS_CONFIRMATION_REQUIRED` | "This change needs you to sign in again. Nothing changed." | "Para este cambio tiene que volver a entrar. Nada cambió." |
| `error.confirmation-required.next` | | "Sign in again with your passkey to confirm it." | "Entre de nuevo con su llave de acceso para confirmarlo." |
| `error.role-unknown.happened` | `ORN_ACS_ROLE_UNKNOWN` | "That role does not exist. Nothing changed." | "Ese rol no existe. Nada cambió." |
| `error.role-unknown.next` | | "Choose one of the roles of the list." | "Elija uno de los roles de la lista." |
| `error.not-in-group.happened` | `ORN_ACS_NOT_IN_GROUP` | "This account is not in the group of administrators. The link still works." | "Esta cuenta no está en el grupo de administradores. El enlace sigue sirviendo." |
| `error.not-in-group.next` | | "Sign in with an account of that group." | "Entre con una cuenta de ese grupo." |
| `error.link-used.happened` | `ORN_IDP_LINK_USED` | "This link no longer works." | "Este enlace ya no sirve." |
| `error.link-used.next` | | "Each link is used only once and expires. Ask whoever invited you for a new one. If you did not use it, tell them that too." | "Cada enlace se usa una sola vez y vence. Pida uno nuevo a quien le invitó. Si usted no lo usó, dígaselo también." |
| `error.link-expired.happened` | `ORN_IDP_LINK_EXPIRED` | "This link no longer works." | "Este enlace ya no sirve." |
| `error.link-expired.next` | | "Each link is used only once and expires. Ask whoever invited you for a new one." | "Cada enlace se usa una sola vez y vence. Pida uno nuevo a quien le invitó." |
| `error.sign-in-failed.happened` | | "Ornis could not complete the sign-in." | "Ornis no pudo completar el inicio de sesión." |
| `error.sign-in-failed.next` | | "Try again. If it happens again, tell an administrator or check, on the computer of Ornis, that the sign-in works." | "Inténtelo de nuevo. Si vuelve a pasar, avise a un administrador o compruebe, en la computadora de Ornis, que el inicio de sesión funciona." |
| `sign-in.again` | | "Sign in again" | "Entrar de nuevo" |
| `sign-in.go-on` | | "Continue" | "Continuar" |
| `sign-in.identifier` | | "Identifier" | "Identificador" |
| `error.not-oidc.happened` | `ORN_IDP_NOT_OIDC` | "That address does not offer a sign-in that Ornis can use (OpenID Connect)." | "Esa dirección no ofrece un inicio de sesión que Ornis pueda usar (OpenID Connect)." |
| `error.not-oidc.next` | | "Check the address, or choose another way to sign in." | "Compruebe la dirección o elija otra forma de entrar." |
| `error.issuer-mismatch.happened` | `ORN_IDP_ISSUER_MISMATCH` | "The provider at that address says that its address is another one: {issuer}." | "El proveedor de esa dirección dice que la suya es otra: {issuer}." |
| `error.issuer-mismatch.next` | | "Write the address exactly as your provider gives it." | "Escriba la dirección exactamente como la da su proveedor." |
| `error.address-refused.happened` | `ORN_IDP_ADDRESS_REFUSED` | "That address cannot be used to sign in." | "Esa dirección no se puede usar para entrar." |
| `error.address-refused.next` | | "Write one that begins with https:// and is not of this computer." | "Escriba una que empiece por https:// y que no sea de esta computadora." |
| `error.acme.unreachable.happened` | `ORN_NET_ACME_UNREACHABLE` | "The service that gives the certificates does not answer." | "El servicio que entrega los certificados no responde." |
| `error.acme.unreachable.next` | | "Check that this computer has internet, and try again. If you already have a certificate, it stays in use." | "Compruebe que esta computadora tenga internet e inténtelo de nuevo. Si ya tiene un certificado, sigue en uso." |
| `error.acme.refused.happened` | `ORN_NET_ACME_REFUSED` | "The service that gives the certificates did not accept the address {name}." | "El servicio que entrega los certificados no aceptó la dirección {name}." |
| `error.acme.refused.next` | | "Check that the domain is written correctly and belongs to your organization. The guide shows the lines that it needs." | "Compruebe que el dominio esté bien escrito y sea de su organización. La guía muestra las líneas que necesita." |
| `error.acme.terms.happened` | `ORN_NET_ACME_REFUSED` | "The service that gives the certificates has new terms." | "El servicio que entrega los certificados tiene condiciones nuevas." |
| `error.acme.terms.next` | | "Read them and accept them, so that the certificates go on being renewed." | "Léalas y acéptelas para que los certificados se sigan renovando." |
| `error.acme.limit.happened` | `ORN_NET_ACME_LIMIT` | "The service that gives the certificates asks to wait until {time}." | "El servicio que entrega los certificados pide esperar hasta {time}." |
| `error.acme.limit.next` | | "You do not need to do anything: Ornis tries again by itself at that time." | "No tiene que hacer nada: Ornis lo intenta de nuevo solo a esa hora." |
| `error.dns.refused.happened` | `ORN_NET_DNS_NOT_UPDATED` | "The server of your domain did not accept the change." | "El servidor de su dominio no aceptó el cambio." |
| `error.dns.refused.next` | | "Check the name of the key, the key and the zone with whoever manages the domain." | "Compruebe el nombre de la clave, la clave y la zona con quien administra el dominio." |
| `error.dns.absent.happened` | `ORN_NET_DNS_NOT_UPDATED` | "The change does not appear in your domain yet." | "El cambio todavía no aparece en su dominio." |
| `error.dns.absent.next` | | "Wait a few minutes and try again. If it happens again, check the lines of the guide." | "Espere unos minutos e inténtelo de nuevo. Si vuelve a pasar, compruebe las líneas de la guía." |
| `error.certificate.unreadable.happened` | `ORN_NET_CERTIFICATE_INVALID` | "The certificate or its key cannot be read. Nothing changed." | "No se puede leer el certificado o su clave. Nada cambió." |
| `error.certificate.unreadable.next` | | "Ask for both in PEM files, with the key not encrypted." | "Pídalos en archivos PEM, con la clave sin cifrar." |
| `error.certificate.other-key.happened` | `ORN_NET_CERTIFICATE_INVALID` | "The key is not the one of this certificate. Nothing changed." | "La clave no es la de este certificado. Nada cambió." |
| `error.certificate.other-key.next` | | "Choose the key that was made together with this certificate." | "Elija la clave que se creó junto con este certificado." |
| `error.certificate.name-missing.happened` | `ORN_NET_CERTIFICATE_INVALID` | "The certificate does not include the address {name}. Nothing changed." | "El certificado no incluye la dirección {name}. Nada cambió." |
| `error.certificate.name-missing.next` | | "Ask for one that includes all these addresses: {names}." | "Pida uno que incluya todas estas direcciones: {names}." |
| `error.certificate.dates.happened` | `ORN_NET_CERTIFICATE_INVALID` | "The certificate is valid only from {start} to {end}. Nothing changed." | "El certificado solo es válido del {start} al {end}. Nada cambió." |
| `error.certificate.dates.next` | | "Check the date of this computer. If it is right, ask for a new certificate." | "Compruebe la fecha de esta computadora. Si es correcta, pida un certificado nuevo." |
| `error.certificate.chain.happened` | `ORN_NET_CERTIFICATE_INVALID` | "The certificate is missing the ones that prove who issued it. Nothing changed." | "Al certificado le faltan los que demuestran quién lo emitió. Nada cambió." |
| `error.certificate.chain.next` | | "Ask for the file with the intermediate certificates included. This computer must also trust that issuer." | "Pida el archivo con los certificados intermedios incluidos. Esta computadora también debe confiar en ese emisor." |
| `error.client-failed.happened` | `ORN_IDP_CLIENT_FAILED` | "The test sign-in of {service} failed." | "La prueba de inicio de sesión de {service} falló." |
| `error.client-failed.next` | | "Compare each value of the list with your provider, and try again." | "Compare cada valor de la lista con su proveedor e inténtelo de nuevo." |
| `mail.action.subject` | | "Ornis: a change that you should know" | "Ornis: un cambio que conviene que conozca" |
| `mail.action` | | "{action}. Who: {actor}. When: {time}. If you did not expect it, ask {actor} in person or by phone." | "{action}. Quién: {actor}. Cuándo: {time}. Si no lo esperaba, pregunte a {actor} en persona o por teléfono." |
| `mail.action.person` | | "{action}: {person}. Who: {actor}. When: {time}. If you did not expect it, ask {actor} in person or by phone." | "{action}: {person}. Quién: {actor}. Cuándo: {time}. Si no lo esperaba, pregunte a {actor} en persona o por teléfono." |
| `mail.passkey-added` | | "A new passkey was added to your account of Ornis. When: {time}. If it was not you, tell whoever manages Ornis at once." | "Se agregó una llave de acceso nueva a su cuenta de Ornis. Cuándo: {time}. Si no fue usted, avise enseguida a quien administra Ornis." |
| `mail.invitation.subject` | | "Your invitation to Ornis" | "Su invitación a Ornis" |
| `mail.invitation` | | "{actor} invites you to Ornis. Open this link on the device where you will work. It works once, until {time}: {link}" | "{actor} le invita a Ornis. Abra este enlace en el dispositivo donde va a trabajar. Funciona una sola vez, hasta {time}: {link}" |
| `mail.registration.subject` | | "Your new access to Ornis" | "Su nuevo acceso a Ornis" |
| `mail.registration` | | "{actor} gave you a link to sign in again to Ornis. Open it on the device where you will work. It works once, until {time}: {link} If you did not ask for it, do not open it and tell {actor} in person or by phone." | "{actor} le dio un enlace para volver a entrar en Ornis. Ábralo en el dispositivo donde va a trabajar. Funciona una sola vez, hasta {time}: {link} Si usted no lo pidió, no lo abra y avise a {actor} en persona o por teléfono." |
| `mail.link.guide` | | "First prepare that device: open {guide} on it and check that it shows this fingerprint: {fingerprint}" | "Antes prepare ese dispositivo: abra en él {guide} y compruebe que muestra esta huella: {fingerprint}" |
| `state.works` | | "Works" | "Funciona" |
| `state.attention` | | "Needs attention" | "Requiere atención" |
| `state.down` | | "Does not answer" | "No responde" |
| `task.finished` | | "The task {task} was interrupted and is now finished." | "La tarea {task} se interrumpió y ya está terminada." |
| `task.undone` | | "The task {task} was interrupted and undone. Nothing changed." | "La tarea {task} se interrumpió y se deshizo. Nada cambió." |
| `task.unsettled.happened` | | "The task {task} could not be undone completely." | "La tarea {task} no se pudo deshacer por completo." |
| `task.unsettled.next` | | "Restart the computer to try again. The services that the task stopped stay stopped until it is undone." | "Reinicie la computadora para intentarlo de nuevo. Los servicios que la tarea detuvo siguen detenidos hasta que se deshaga." |
| `task.unfinished.happened` | | "The task {task} is not finished yet." | "La tarea {task} todavía no ha terminado." |
| `task.unfinished.next` | | "Ornis tries again every minute. The services that the task stopped stay stopped until it ends." | "Ornis lo intenta de nuevo cada minuto. Los servicios que la tarea detuvo siguen detenidos hasta que termine." |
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
| `error.upgrade.not-begun.happened` | `ORN_UPG_ORNIS_FAILED` | "The new version could not check this installation. Nothing was changed, and Ornis goes on working." | "La versión nueva no pudo comprobar esta instalación. No se cambió nada y Ornis sigue funcionando." |
| `error.upgrade.ornis-failed.next` | | "Create the diagnostic report and send it to whoever helps you." | "Cree el informe de diagnóstico y envíelo a quien le ayuda." |
| `error.upgrade.no-path.happened` | `ORN_UPG_NO_PATH` | "This installation cannot go directly to the version {row}. Nothing changed." | "Esta instalación no puede pasar directamente a la versión {row}. Nada cambió." |
| `error.upgrade.no-path.next` | | "Choose another version of the list." | "Elija otra versión de la lista." |
| `error.upgrade.rows-missing.happened` | `ORN_UPG_ROWS_MISSING` | "More files are needed to reach the version {row}. Nothing changed." | "Faltan archivos para llegar a la versión {row}. Nada cambió." |
| `error.upgrade.rows-missing.next` | | "Download these files and load them too: {files}." | "Descargue estos archivos y cárguelos también: {files}." |
| `error.platform.happened` | `ORN_INS_PLATFORM_UNSUPPORTED` | "This version of Ornis does not work on this type of computer ({platform}). Nothing changed." | "Esta versión de Ornis no funciona en este tipo de computadora ({platform}). Nada cambió." |
| `error.platform.next` | | "Use one of the computers that the download page lists." | "Use una de las computadoras que indica la página de descarga." |
| `error.ornis-absent.happened` | `ORN_INS_ORNIS_ABSENT` | "Ornis does not answer, so it was not updated. Nothing changed." | "Ornis no responde, así que no se actualizó. Nada cambió." |
| `error.ornis-absent.next` | | "Restart the computer and run the installer again. If it happens again, run: ornis rescue." | "Reinicie la computadora y ejecute el instalador de nuevo. Si vuelve a pasar, ejecute: ornis rescue." |
| `error.backup-incomplete.happened` | `ORN_BKP_INCOMPLETE` | "The backup was not completed because of {item}." | "La copia de seguridad no se completó por {item}." |
| `error.backup-incomplete.next` | | "Make a backup now. If it fails again, create the diagnostic report." | "Haga una copia ahora. Si vuelve a fallar, cree el informe de diagnóstico." |
| `error.backup-folder-absent.happened` | `ORN_BKP_FOLDER_ABSENT` | "The backup folder {folder} is not there, or it is that of another disk." | "La carpeta de copias de seguridad {folder} no está, o es la de otro disco." |
| `error.backup-folder-absent.next` | | "Connect the disk or choose another folder." | "Conecte el disco o elija otra carpeta." |
| `error.backup-test.happened` | `ORN_BKP_TEST_FAILED` | "The restore test of the backup failed." | "La prueba de restauración de la copia de seguridad falló." |
| `error.backup-test.next` | | "Make a backup now. If it fails again, create the diagnostic report." | "Haga una copia ahora. Si vuelve a fallar, cree el informe de diagnóstico." |
| `error.backup-row.happened` | `ORN_BKP_ROW_UNKNOWN` | "This backup was made with the version {row}, which this one cannot restore. Nothing changed." | "Esta copia de seguridad se hizo con la versión {row}, y esta no puede restaurarla. Nada cambió." |
| `error.backup-row.next` | | "Install the version {row} on an empty computer and restore the backup there. Then update that installation." | "Instale la versión {row} en una computadora vacía y restaure allí la copia. Después actualice esa instalación." |
| `error.restore-key.happened` | `ORN_BKP_KEY_WRONG` | "This key does not open this backup. Nothing changed." | "Esta clave no abre esta copia de seguridad. Nada cambió." |
| `error.restore-key.next` | | "Scan or type the key of the sheet that was in use when this backup was made." | "Escanee o escriba la clave de la hoja que estaba en uso cuando se hizo esta copia." |
| `error.restore-check-code.happened` | `ORN_BKP_SIGNATURE_INVALID` | "The check code is not that of this backup. Nothing changed." | "El código de comprobación no es el de esta copia de seguridad. Nada cambió." |
| `error.restore-check-code.next` | | "Scan or type the check code of the sheet of that time. If it is the right one, do not use this backup: another person may have made it." | "Escanee o escriba el código de comprobación de la hoja de ese momento. Si es el correcto, no use esta copia: puede haberla hecho otra persona." |
| `error.restore-damaged.happened` | `ORN_BKP_INCOMPLETE` | "This backup is damaged. Nothing changed." | "Esta copia de seguridad está dañada. Nada cambió." |
| `error.restore-damaged.next` | | "Choose another backup." | "Elija otra copia de seguridad." |
| `error.restore-unreadable.happened` | `ORN_BKP_INCOMPLETE` | "One part of this installation cannot be read: {item}. Nothing changed." | "No se puede leer una parte de esta instalación: {item}. Nada cambió." |
| `error.restore-unreadable.next` | | "Go on without that part, or create the diagnostic report before you decide." | "Continúe sin esa parte, o cree el informe de diagnóstico antes de decidir." |
| `error.seals-unreachable.happened` | `ORN_BKP_SEALS_UNREACHABLE` | "No time-stamping service gave a right answer. Nothing was turned on." | "Ningún servicio de sellado de tiempo dio una respuesta correcta. No se activó nada." |
| `error.seals-unreachable.next` | | "Check the connection to the internet and try again, or skip this step and turn it on later." | "Compruebe la conexión a internet e inténtelo de nuevo, u omita este paso y actívelo más tarde." |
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
| `restore.partial-question` | | "Ornis cannot read {item}, so it cannot keep it. Everything else is kept in a file. This restore cannot be undone." | "Ornis no puede leer {item}, así que no puede guardarlo. Todo lo demás se guarda en un archivo. Esta restauración no se puede deshacer." |
| `restore.partial-kept` | | "What could be read was kept in {file}. This restore cannot be undone." | "Lo que se pudo leer se guardó en {file}. Esta restauración no se puede deshacer." |
| `error.network-public.happened` | `ORN_INS_NETWORK_PUBLIC` | "Windows treats the network of this computer as public, and stops other devices from reaching it." | "Windows trata la red de esta computadora como pública e impide que otros dispositivos lleguen a ella." |
| `error.network-public.next` | | "If it is the network of your home or office, choose Private network in the settings of Windows, and try again. Do not change it in a hotel, a café or an airport." | "Si es la red de su casa o de su oficina, elija Red privada en la configuración de Windows e inténtelo de nuevo. No lo cambie en un hotel, un café o un aeropuerto." |
| `error.name-unresolved.happened` | `ORN_INS_NAME_UNRESOLVED` | "This computer does not find {name} at its own address." | "Esta computadora no encuentra {name} en su propia dirección." |
| `error.name-unresolved.next` | | "Restart this computer, and try again." | "Reinicie esta computadora e inténtelo de nuevo." |
| `error.devices-refused.happened` | `ORN_INS_FIREWALL_REFUSES` | "Another rule of the firewall of this computer refuses the other devices." | "Otra regla del firewall de esta computadora rechaza a los demás dispositivos." |
| `error.devices-refused.next` | | "Ask whoever wrote that rule to allow your internal network, and try again." | "Pida a quien escribió esa regla que permita su red interna, e inténtelo de nuevo." |
| `return.withdrawn` | | "The version {new} was withdrawn because of a security fault: {advisory}. Go back only if you cannot wait." | "La versión {new} se retiró por un fallo de seguridad: {advisory}. Vuelva a ella solo si no puede esperar." |

## Notices

`Place` is the stable identifier of where the button of the notice leads (NTC-1.3); the console gives
each its address. A text whose key ends in `-by` takes the place of the one without it when the device or the program is known: it is the same
notice, with the same cause (NTC-1.8).

| Key | Severity | Place | English | Spanish |
|---|---|---|---|---|
| `notice.backup-failed` | severe | `backups` | "The backup failed." | "La copia de seguridad falló." |
| `notice.restore-test-failed` | severe | `backups` | "The restore test of the backup failed." | "La prueba de restauración de la copia de seguridad falló." |
| `notice.rescue-used` | severe | `people` | "The rescue was used on this installation." | "Se usó el rescate en esta instalación." |
| `notice.no-administrator` | severe | `people` | "No administrator can sign in." | "Ningún administrador puede iniciar sesión." |
| `notice.certificate-ending` | severe | `address` | "The certificate of {name} ends in less than 7 days." | "El certificado de {name} termina en menos de 7 días." |
| `notice.certificate-company-ending` | severe | `address` | "The certificate of your organization ends on {date}. Load a new one now, or Ornis will stop opening." | "El certificado de su organización termina el {date}. Cargue uno nuevo ahora, o Ornis dejará de abrirse." |
| `notice.row-withdrawn` | severe | `versions` | "The installed version was withdrawn." | "La versión instalada fue retirada." |
| `notice.name-taken` | severe | `address` | "Another device uses the name {name}." | "Otro dispositivo usa el nombre {name}." |
| `notice.name-taken-by` | severe | `address` | "Another device, {address}, uses the name {name}." | "Otro dispositivo, {address}, usa el nombre {name}." |
| `notice.port-taken` | severe | `address` | "Another program uses the port {port}." | "Otro programa usa el puerto {port}." |
| `notice.port-taken-by` | severe | `address` | "The program {program} uses the port {port}, which Ornis needs." | "El programa {program} usa el puerto {port}, que Ornis necesita." |
| `notice.disk-almost-full` | severe | `disk` | "The disk of {folder} has less than 2 GB free." | "El disco de {folder} tiene menos de 2 GB libres." |
| `notice.clock-moved` | severe | `clock` | "The clock of this computer is wrong by more than 5 minutes." | "El reloj de esta computadora tiene un error de más de 5 minutos." |
| `notice.second-passkey` | attention | `account` | "Register a second passkey." | "Registre una segunda llave de acceso." |
| `notice.second-administrator` | attention | `people` | "Name a second administrator." | "Nombre a un segundo administrador." |
| `notice.outside-copy` | attention | `seals` | "Choose an outside copy of the seals." | "Elija una copia externa de los sellos." |
| `notice.certificate-last-third` | attention | `address` | "The certificate of {name} was not renewed yet." | "El certificado de {name} todavía no se renovó." |
| `notice.certificate-company` | attention | `address` | "The certificate of your organization ends on {date}. Ask for a new one and load it here." | "El certificado de su organización termina el {date}. Pida uno nuevo y cárguelo aquí." |
| `notice.certificate-terms` | attention | `address` | "Accept the new terms so that the certificates go on being renewed." | "Acepte las condiciones nuevas para que los certificados se sigan renovando." |
| `notice.no-address` | attention | `address` | "This computer is not connected to a network, so the other devices cannot reach Ornis. Connect it to your network." | "Esta computadora no está conectada a una red, así que los demás dispositivos no pueden llegar a Ornis. Conéctela a su red." |
| `notice.names-not-published` | attention | `address` | "The other devices cannot find Ornis by its name now. We keep trying by ourselves." | "Los demás dispositivos no pueden encontrar Ornis por su nombre ahora. Seguimos intentándolo solos." |
| `notice.names-address-changed` | attention | `names` | "This computer has another address, {address}. Add the names again on the devices or in the router where you added them by hand." | "Esta computadora tiene otra dirección, {address}. Añada otra vez los nombres en los dispositivos o en el router donde los añadió a mano." |
| `notice.public-address` | attention | `address` | "This computer has a public address on the internet ({address}). Ornis accepts only your internal network. Check that the firewall stays on." | "Esta computadora tiene una dirección pública en internet ({address}). Ornis solo acepta su red interna. Compruebe que el firewall siga encendido." |
| `notice.backup-room-low` | attention | `backups` | "The backup folder is running out of space." | "La carpeta de copias de seguridad se está quedando sin espacio." |
| `notice.recovery-key-test` | attention | `backups` | "Check that your recovery key still opens the backups. Have the recovery sheet at hand." | "Compruebe que su clave de recuperación todavía abre las copias de seguridad. Tenga a mano la hoja de recuperación." |
| `notice.backup-none-in-folder` | attention | `backups` | "The new backup folder {folder} has no backup yet. Make one now." | "La carpeta nueva {folder} todavía no tiene ninguna copia de seguridad. Haga una ahora." |
| `notice.check-code-not-kept` | attention | `backups` | "Keep the new check code of the backups. Until then, the earlier one is used." | "Guarde el código nuevo de comprobación de las copias. Hasta entonces se usa el anterior." |
| `notice.recovery-key-changed` | severe | `backups` | "The recovery key was changed. If it was not you, look at the record of Ornis." | "Se cambió la clave de recuperación. Si no fue usted, mire el registro de Ornis." |
| `notice.outside-copy-stopped` | attention | `seals` | "The outside copy of the seals has not worked since {time}." | "La copia externa de los sellos no funciona desde {time}." |
| `notice.disk-low` | attention | `disk` | "The disk of {folder} is running out of space." | "El disco de {folder} se está quedando sin espacio." |
| `notice.no-device` | attention | `devices` | "No other device has arrived yet." | "Todavía no llegó ningún otro dispositivo." |
| `notice.no-version-check` | attention | `versions` | "The versions were not checked for 14 days." | "Hace 14 días que no se comprueban las versiones." |
| `notice.memory-near-limit` | attention | `services` | "The service {service} is near its memory limit." | "El servicio {service} está cerca de su límite de memoria." |
| `notice.upgrade-available` | attention | `versions` | "A later version is available." | "Hay una versión posterior disponible." |
| `notice.review-administrators` | attention | `people` | "Review who is an administrator." | "Revise quién es administrador." |
| `notice.backup-missed` | attention | `backups` | "A backup was missed because the computer was off or asleep. The next one: {time}." | "No se hizo una copia de seguridad porque la computadora estaba apagada o suspendida. La próxima: {time}." |
| `notice.record-altered` | severe | `record` | "The record of ornis was changed outside ornis. The first entry that fails is {entry}." | "El registro de ornis se modificó fuera de ornis. La primera entrada que falla es la {entry}." |
| `notice.roles-differ` | severe | `people` | "The permissions of {name} were changed outside ornis." | "Los permisos de {name} se modificaron fuera de ornis." |
| `notice.passkey-removed` | severe | `people` | "A passkey of {name} was removed because it was not made from Ornis. If {name} did not make it, somebody used an open session: check with {name} who uses its devices." | "Se quitó una llave de acceso de {name} porque no se creó desde Ornis. Si {name} no la creó, alguien usó una sesión abierta: averigüe con {name} quién usa sus dispositivos." |
| `notice.local-call-taken` | severe | `services` | "Another program is answering in place of a part of ornis. Nothing was sent to it." | "Otro programa responde en lugar de una parte de ornis. No se le envió nada." |
| `notice.backup-folder-absent` | severe | `backups` | "The backup folder {folder} cannot be reached. Connect the disk or choose another folder." | "No se puede acceder a la carpeta de copias de seguridad {folder}. Conecte el disco o elija otra carpeta." |
| `notice.upgrade-failed` | severe | `versions` | "Update Ornis yourself when you can. Last night it could not, and the version from before is working." | "Actualice Ornis usted cuando pueda. Anoche no se pudo, y la versión anterior está funcionando." |
| `notice.engine-unsupported` | severe | `services` | "Update {engine}. Ornis does not support the version {version}." | "Actualice {engine}. Ornis no admite la versión {version}." |
| `notice.compose-changed` | attention | `services` | "Change the services only from this console. The Compose file was changed by hand and was made again." | "Cambie los servicios solo desde esta consola. El archivo de Compose se modificó a mano y se creó de nuevo." |
| `notice.many-administrators` | attention | `people` | "There are {count} administrators, and each one can change everything." | "Hay {count} administradores, y cada uno puede cambiarlo todo." |
| `notice.administrator-absent` | attention | `people` | "{name} manages Ornis and has not signed in for 90 days. Check that the role is still needed." | "{name} administra Ornis y no ha entrado en 90 días. Revise si todavía necesita ese rol." |
| `notice.administrator-waits` | severe | `people` | "{name} registered a new passkey and waits to manage Ornis again. Confirm it only after you speak with {name}." | "{name} registró una llave de acceso nueva y espera volver a administrar Ornis. Confírmelo solo después de hablar con {name}." |
| `notice.sensitive-change` | attention | `record` | "{actor} made an important change: {action}. Check that it was expected." | "{actor} hizo un cambio importante: {action}. Compruebe que era esperado." |

## Console

What only the console shows, where the sketch gives no sentence (EXP-7.5). Its catalog is that of the console (ENG-1.9). An action of the record that is not here nor
in the sketch shows its key (ADM-6.8). `backup.failed.nights` goes before the cause. On the page of the services, the title says what
the person loses, in place of `error.service-down.happened`; the cause goes last, beside the code, when it is that of a module, because its words are in English. A step says what it
will do (`.waiting`) until it ends, and what it did (`.done`) only then.

| Key | English | Spanish |
|---|---|---|
| `console.missing-page.title` | "This page does not exist" | "Esta página no existe" |
| `console.missing-page.why` | "The address may be old or incomplete." | "La dirección puede ser antigua o estar incompleta." |
| `console.missing-page.go` | "Go to Installation" | "Ir a Instalación" |
| `console.order.not-arrived` | "The order did not reach Ornis. Nothing changed." | "La orden no llegó a Ornis. Nada cambió." |
| `console.order.try-again` | "Try again" | "Volver a intentarlo" |
| `console.confirmation.sign-again` | "To confirm, you will sign in again with your passkey. The dashboards that you have open will ask for it too." | "Para confirmar, volverá a entrar con su llave de acceso. Los tableros que tenga abiertos también se la pedirán." |
| `console.error.unknown.happened` | "Ornis could not complete this action." | "Ornis no pudo completar esta acción." |
| `console.error.unknown.next` | "Try again. If it happens again, create the diagnostic report and send it to whoever helps you." | "Inténtelo de nuevo. Si vuelve a pasar, cree el informe de diagnóstico y envíelo a quien le ayuda." |
| `console.session.ended-hours` | "8 hours passed since you signed in and we closed it for security. Running tasks go on." | "Pasaron 8 horas desde que entró y la cerramos por seguridad. Las tareas en marcha continúan." |
| `console.account.title` | "Your account" | "Su cuenta" |
| `console.account.language` | "Language" | "Idioma" |
| `console.account.sign-out` | "Sign out" | "Cerrar la sesión" |
| `console.notice.close` | "Close the notice" | "Cerrar el aviso" |
| `console.notice.not-wanted` | "I do not want it" | "No lo quiero" |
| `console.notice.count` | "It happened {count} times." | "Ocurrió {count} veces." |
| `console.service.start-again` | "Start it again" | "Iniciarlo de nuevo" |
| `console.services.boards-down` | "The dashboards have not answered since {time}" | "Los tableros no responden desde {time}" |
| `console.services.data-down` | "The data queries have not answered since {time}" | "Las consultas de datos no responden desde {time}" |
| `console.services.sign-in-down` | "The sign-in has not answered since {time}" | "El inicio de sesión no responde desde {time}" |
| `console.services.others-work` | "The other services work." | "Los demás servicios funcionan." |
| `console.services.detail` | "Detail for support: {cause}" | "Detalle para soporte: {cause}" |
| `console.home.unknown` | "We cannot see the state of Ornis now" | "Ahora no podemos ver el estado de Ornis" |
| `console.home.unknown.why` | "The last we knew was {ago}. We keep trying by ourselves." | "Lo último que supimos fue {ago}. Seguimos intentándolo solos." |
| `console.home.attention` | "Something needs your attention" | "Algo requiere su atención" |
| `console.account.signing-out` | "Your session is not closed yet. We are trying again: do not leave this computer." | "Su sesión todavía no está cerrada. Lo estamos intentando de nuevo: no deje esta computadora." |
| `console.record.more-failed` | "The earlier entries could not be loaded." | "No se pudieron cargar las entradas anteriores." |
| `console.record.changed` | "The record changed while you were reading it. Look at it again before you mark it." | "El registro cambió mientras lo leía. Revíselo otra vez antes de marcarlo." |
| `console.task.goes-on-retry` | "The task does not stop because of this. We try again by ourselves every 5 seconds." | "La tarea no se detiene por esto. Volvemos a intentarlo solos cada 5 segundos." |
| `console.task.started-by-you` | "You started it at {moment}." | "La empezó usted: {moment}." |
| `console.task.last-known` | "The last we knew: {moment}" | "Lo último que supimos: {moment}" |
| `console.devices.hint-unnamed` | "The phones, tablets and other computers of your network can open Ornis. Each person still needs their passkey. The internet stays closed." | "Los teléfonos, las tabletas y las otras computadoras de su red podrán abrir Ornis. Cada persona sigue necesitando su llave de acceso. Internet sigue cerrado." |
| `console.devices.confirm-unnamed` | "The devices of your network can open Ornis. The firewall of this computer will accept those connections." | "Los dispositivos de su red podrán abrir Ornis. El firewall de esta computadora aceptará esas conexiones." |
| `step.devices.network.waiting` | "We will check that your network is a private one." | "Comprobaremos que su red sea privada." |
| `step.devices.firewall.waiting` | "We will let in only your internal network." | "Dejaremos entrar solo a su red interna." |
| `step.devices.names.waiting` | "The other devices will be able to find this address." | "Los demás dispositivos podrán encontrar esta dirección." |
| `step.devices.sleep.waiting` | "We will check whether this computer sleeps by itself: while it sleeps, nobody can use Ornis." | "Comprobaremos si esta computadora se suspende sola: mientras está suspendida, nadie puede usar Ornis." |
| `step.devices.sleep.done` | "This computer does not sleep while plugged in." | "Esta computadora no se suspende mientras está enchufada." |
| `console.services.one-down` | "One service does not answer" | "Un servicio no responde" |
| `console.services.some-down` | "{count} services do not answer" | "{count} servicios no responden" |
| `console.services.one-attention` | "A service needs attention" | "Un servicio requiere atención" |
| `console.services.some-attention` | "{count} services need attention" | "{count} servicios requieren atención" |
| `console.backup.pause.title` | "Make a backup now?" | "¿Hacer una copia ahora?" |
| `console.backup.pause.minutes` | "Ornis will stop for about {minutes} minutes while the backup is made. The dashboards come back by themselves." | "Ornis se detendrá unos {minutes} minutos mientras se hace la copia. Los tableros vuelven solos." |
| `console.backup.pause.unknown` | "Ornis will stop while the backup is made. The dashboards come back by themselves." | "Ornis se detendrá mientras se hace la copia. Los tableros vuelven solos." |
| `console.backup.failed.nights` | "It happened {count} nights in a row." | "Pasó {count} noches seguidas." |
| `console.backup.failed.room` | "There was not enough room in {folder}." | "No había espacio suficiente en {folder}." |
| `console.backup.failed.check` | "A part of the backup did not pass its check." | "Una parte de la copia no pasó su comprobación." |
| `console.backup.failed.room.next` | "Free some space and make a backup now." | "Libere espacio y haga una copia ahora." |
| `console.backup.failed.next` | "Make a backup now. If it fails again, create the diagnostic report." | "Haga una copia ahora. Si vuelve a fallar, cree el informe de diagnóstico." |
| `console.backup.test.not-yet` | "Not yet" | "Todavía no" |
| `console.record.role-changed` | "Role changed" | "Rol cambiado" |
| `console.record.upgrade` | "Ornis was updated from {old} to {new}" | "Ornis se actualizó de {old} a {new}" |
| `console.record.returned` | "Ornis went back from {old} to {new}" | "Ornis volvió de {old} a {new}" |
| `console.record.restore` | "Backup restored" | "Copia de seguridad restaurada" |
| `console.record.rescue` | "The rescue was used" | "Se usó el rescate" |
| `console.record.exposure-changed` | "Access from other devices changed" | "Cambió el acceso desde otros dispositivos" |
| `console.record.certificate-loaded` | "Certificate of the organization loaded" | "Certificado de la organización cargado" |
| `console.record.domain-permission` | "Permission of the domain changed" | "Permiso del dominio cambiado" |
| `console.record.terms-accepted` | "Terms of the certificates accepted" | "Condiciones de los certificados aceptadas" |
| `console.record.key-rotated` | "Internal keys changed" | "Claves internas cambiadas" |
| `console.record.not-wanted` | "Marked as not wanted: {item}" | "Marcado como no deseado: {item}" |
| `console.record.task-settled` | "An interrupted task was settled" | "Se resolvió una tarea interrumpida" |
| `console.record.reviewed` | "Record marked as reviewed" | "Registro marcado como revisado" |
| `console.record.actor.rescue` | "Rescue" | "Rescate" |
| `console.record.actor.installer` | "Installer" | "Instalador" |
| `console.record.review` | "Mark as reviewed" | "Marcar como revisado" |
| `console.record.review.effect` | "The notice goes away and the review stays in the record, with your name. Nothing is repaired." | "El aviso desaparece y la revisión queda en el registro, con su nombre. Nada se repara." |
| `console.task.backup` | "backup" | "copia de seguridad" |
| `console.task.exposure` | "access from other devices" | "acceso desde otros dispositivos" |
| `console.task.restart` | "restart of a service" | "reinicio de un servicio" |
| `console.task.uninstall` | "uninstall" | "desinstalación" |
| `console.task.other` | "task of Ornis" | "tarea de Ornis" |
| `console.internet.open` | "Open" | "Abierto" |
| `console.task.title.running` | "Task running: {task}" | "Tarea en curso: {task}" |
| `console.task.title.finished` | "Task finished: {task}" | "Tarea terminada: {task}" |
| `console.task.title.failed` | "The task failed: {task}" | "La tarea falló: {task}" |
| `console.task.started-by-person` | "{name} started it at {moment}." | "La empezó {name}: {moment}." |
| `console.task.started-by-ornis` | "Ornis started it at {moment}." | "La empezó Ornis: {moment}." |
| `console.task.begun-by-you` | "You started it." | "La empezó usted." |
| `console.task.begun-by-person` | "{name} started it." | "La empezó {name}." |
| `console.task.begun-by-ornis` | "Ornis started it." | "La empezó Ornis." |
| `console.task.close-page` | "You can close this page: the task goes on by itself." | "Puede cerrar esta página: la tarea sigue sola." |
| `console.task.goes-on` | "The task does not stop because of this." | "La tarea no se detiene por esto." |
| `console.network.unnamed` | "your network" | "su red" |
| `console.seals.off` | "Off" | "Desactivada" |
| `console.seals.without` | "{state}. Without an outside copy: {modules}." | "{state}. Sin copia externa: {modules}." |
| `console.notice.severe` | "Severe notice." | "Aviso grave." |
| `console.record.review.title` | "Mark the record as reviewed?" | "¿Marcar el registro como revisado?" |
| `console.backup.state.failed` | "Failed" | "Falló" |
| `check.smart-app-control` | "Smart App Control is on in Windows. It may block a part of Ornis without asking. If that happens, the installation stops, undoes what it did and says so." | "El Control inteligente de aplicaciones de Windows está activado. Puede bloquear una parte de Ornis sin preguntar. Si pasa, la instalación se detiene, deshace lo hecho y se lo dice." |
| `console.home.paused` | "Ornis is paused" | "Ornis está en pausa" |
| `console.record.paused` | "Ornis was paused" | "Ornis se puso en pausa" |
| `console.record.resumed` | "Ornis was resumed" | "Ornis se reanudó" |
| `console.record.person-invited` | "Person invited" | "Persona invitada" |
| `console.record.person-registering` | "New registration link given" | "Enlace nuevo de registro entregado" |
| `console.record.person-confirmed` | "Administrator confirmed again" | "Administración confirmada de nuevo" |
| `console.record.person-deactivated` | "Person deactivated" | "Persona desactivada" |
| `console.record.person-activated` | "Person activated again" | "Persona activada de nuevo" |
| `console.record.person-removed` | "Person removed" | "Persona quitada" |
| `console.record.link-used` | "One-time link used" | "Enlace de un solo uso utilizado" |
| `console.record.link-cancelled` | "One-time link cancelled" | "Enlace de un solo uso cancelado" |
| `console.record.passkey-added` | "Second passkey registered" | "Segunda llave de acceso registrada" |
| `console.record.passkey-removed` | "Passkey removed" | "Llave de acceso quitada" |
| `console.record.passkey-reviewed` | "Removed passkey reviewed" | "Llave de acceso quitada, revisada" |
| `console.record.key-reviewed` | "Change of the recovery key reviewed" | "Cambio de la clave de recuperación revisado" |
| `console.record.administrators-reviewed` | "Administrators reviewed" | "Administradores revisados" |
| `console.record.setting-changed` | "Setting changed: {item}" | "Ajuste cambiado: {item}" |
| `console.item.backup-folder` | "folder of the backups" | "carpeta de las copias de seguridad" |
| `console.item.backups-kept` | "number of backups that are kept" | "cantidad de copias que se conservan" |
| `console.item.outside-copy` | "outside copy of the seals" | "copia externa de los sellos" |
| `console.record.archive-removed` | "Archive of a restore deleted" | "Archivo de una restauración eliminado" |
| `console.record.uninstall-requested` | "Uninstalling Ornis was asked for" | "Se pidió desinstalar Ornis" |
| `console.record.uninstall` | "Ornis was uninstalled" | "Ornis se desinstaló" |
| `page.paused.title` | "The dashboards are paused" | "Los tableros están en pausa" |
| `page.paused.next` | "Whoever manages Ornis paused them and will resume them. Your data is safe." | "Quien administra Ornis los puso en pausa y los reanudará. Sus datos están a salvo." |
| `console.backup.failed.folder` | "The disk {folder} is not connected." | "El disco {folder} no está conectado." |

| `uninstall.last-step.title` | "One step is left, on the computer of Ornis" | "Falta un paso, en la computadora de Ornis" |
| `uninstall.last-step.body` | "The last backup is ready in {folder}. Nothing has been removed yet." | "La última copia de seguridad está lista en {folder}. Todavía no se ha quitado nada." |
| `uninstall.last-step.windows` | "On that computer, open Settings, then Installed apps, look for Ornis and choose Uninstall." | "En esa computadora, abra Configuración, después Aplicaciones instaladas, busque Ornis y elija Desinstalar." |
| `uninstall.last-step.linux` | "On that computer, open a terminal and type: {command}" | "En esa computadora, abra una terminal y escriba: {command}" |
| `uninstall.last-step.why` | "It is done there so that nobody can delete Ornis from another place." | "Se hace allí para que nadie pueda borrar Ornis desde otro lugar." |
| `uninstall.on-computer.backup` | "The last good backup is of {moment}, in {folder}. It is kept." | "La última copia de seguridad correcta es de {moment}, en {folder}. Se conserva." |
| `uninstall.on-computer.no-backup` | "There is no backup. If you go on, the data of Ornis is lost." | "No hay ninguna copia de seguridad. Si continúa, los datos de Ornis se pierden." |
| `recovery-key.lost.title` | "One step on the computer of Ornis" | "Un paso en la computadora de Ornis" |
| `recovery-key.lost.windows` | "On that computer, press the Windows key and R, paste this and press Enter: {command}" | "En esa computadora, pulse la tecla Windows y R, pegue esto y pulse Intro: {command}" |
| `recovery-key.lost.linux` | "On that computer, open a terminal and type: {command}" | "En esa computadora, abra una terminal y escriba: {command}" |
| `recovery-key.lost.why` | "It is done there so that nobody can change the key from another place. This page goes on by itself." | "Se hace allí para que nadie pueda cambiar la clave desde otro lugar. Esta página sigue sola." |
| `recovery-key.on-computer.ask` | "Allow a new recovery key? Every device will have to trust the new certificate, and the earlier backups are deleted after the next good one." | "¿Permitir una clave de recuperación nueva? Cada dispositivo tendrá que confiar en el certificado nuevo, y las copias anteriores se borran después de la próxima correcta." |
| `recovery-key.on-computer.ask-public` | "Allow a new recovery key? The earlier backups are deleted after the next good one." | "¿Permitir una clave de recuperación nueva? Las copias anteriores se borran después de la próxima correcta." |
| `recovery-key.on-computer.done` | "Allowed for 15 minutes. Go back to the page of Ornis." | "Permitido durante 15 minutos. Vuelva a la página de Ornis." |
| `recovery-key.on-computer.answer` | "Type yes and press Enter to allow it." | "Escriba sí y pulse Intro para permitirla." |
| `recovery-key.on-computer.declined` | "Nothing changed." | "Nada cambió." |
| `recovery-key.on-computer.refused` | "Nothing changed. Only an administrator of this computer can allow it." | "Nada cambió. Solo un administrador de esta computadora puede permitirla." |
| `recovery-key.on-computer.failed` | "Nothing changed. Ornis does not answer on this computer, or it has no recovery key yet." | "Nada cambió. Ornis no responde en esta computadora, o todavía no tiene clave de recuperación." |
| `recovery-key.on-computer.close` | "Press Enter to close this window." | "Pulse Intro para cerrar esta ventana." |
| `page.paused.manage` | "Do you manage this installation?" | "¿Administra esta instalación?" |
| `page.paused.console` | "Open the console" | "Abrir la consola" |
| `page.guide.title` | "Prepare this device" | "Prepare este dispositivo" |
| `page.guide.lead` | "It takes about 5 minutes, only once." | "Son unos 5 minutos, una sola vez." |
| `page.guide.android` | "On an Android phone or tablet" | "En un teléfono o una tableta Android" |
| `page.guide.windows` | "On a Windows computer" | "En una computadora con Windows" |
| `page.guide.download` | "Download the certificate" | "Descargue el certificado" |
| `page.guide.download-button` | "Download" | "Descargar" |
| `page.guide.android.install` | "Install it" | "Instálelo" |
| `page.guide.android.install-how` | "Open Settings, touch the magnifying glass and type <b>CA certificate</b>. Touch <b>Install anyway</b> and choose the file <b>root</b>." | "Abra Ajustes, toque la lupa y escriba <b>certificado CA</b>. Toque <b>Instalar de todos modos</b> y elija el archivo <b>root</b>." |
| `page.guide.compare` | "Compare the code" | "Compare el código" |
| `page.guide.android.compare-how` | "In Settings, search for <b>trusted credentials</b>, tab <b>User</b>, and touch the certificate of Ornis. Its SHA-256 fingerprint must be the same as the code of your invitation, or of the screen of Ornis. If it is not, <b>stop</b>, remove it and tell whoever invited you." | "En Ajustes, busque <b>credenciales de confianza</b>, pestaña <b>Usuario</b>, y toque el certificado de Ornis. Su huella SHA-256 debe ser igual al código de su invitación, o al de la pantalla de Ornis. Si no lo es, <b>no siga</b>, quítelo y avise a quien le invitó." |
| `page.guide.windows.open` | "Open it" | "Ábralo" |
| `page.guide.windows.open-how` | "Open the file <b>root</b> in the Downloads folder and press <b>Install Certificate</b>." | "Abra el archivo <b>root</b> de la carpeta Descargas y pulse <b>Instalar certificado</b>." |
| `page.guide.windows.place` | "Choose where to keep it" | "Elija dónde guardarlo" |
| `page.guide.windows.place-how` | "Leave <b>Current User</b> and press Next. Choose <b>Place all certificates in the following store</b>, press Browse and choose <b>Trusted Root Certification Authorities</b>." | "Deje <b>Usuario actual</b> y pulse Siguiente. Elija <b>Colocar todos los certificados en el siguiente almacén</b>, pulse Examinar y elija <b>Entidades de certificación raíz de confianza</b>." |
| `page.guide.windows.compare-how` | "Before you accept, check that the SHA-256 fingerprint of the certificate is the same as the code of your invitation, or of the screen of Ornis. If it is not, <b>stop</b> and tell whoever invited you." | "Antes de aceptar, compruebe que la huella SHA-256 del certificado sea igual al código de su invitación, o al de la pantalla de Ornis. Si no lo es, <b>no siga</b> y avise a quien le invitó." |
| `page.guide.windows.accept` | "Accept" | "Acepte" |
| `page.guide.windows.accept-how` | "Press Finish. Windows asks you to confirm: press <b>Yes</b>." | "Pulse Finalizar. Windows pide confirmar: pulse <b>Sí</b>." |
| `page.guide.invitation` | "Open your invitation" | "Abra su invitación" |
| `page.guide.invitation-how` | "Scan the second code, or touch the link you received. Without an invitation, open the address of Ornis." | "Escanee el segundo código, o toque el enlace que recibió. Sin una invitación, abra la dirección de Ornis." |
| `page.guide.warning` | "It must open without warnings. If the browser says the connection is not secure, stop: something is wrong." | "Debe abrirse sin avisos. Si el navegador dice que la conexión no es segura, no siga: algo no está bien." |
| `page.opening.text` | "Ornis is opening. If nothing changes in a few seconds, open it again." | "Ornis se está abriendo. Si en unos segundos no cambia nada, ábralo de nuevo." |
| `page.opening.again` | "Open Ornis again" | "Abrir Ornis de nuevo" |
| `page.maintenance.title` | "Under maintenance until {time}" | "En mantenimiento hasta las {time}" |
| `page.maintenance.zone` | "Time of {zone}" | "Hora de {zone}" |
| `page.maintenance.next` | "The dashboards come back by themselves when it ends. Open this page again after that time." | "Los tableros vuelven solos cuando termine. Abra esta página de nuevo después de esa hora." |
| `page.maintenance.console` | "See the progress in the console" | "Ver el avance en la consola" |
| `icon.pause` | "Pause Ornis" | "Pausar Ornis" |
| `icon.resume` | "Resume" | "Reanudar" |
| `icon.launcher` | "Pause or resume Ornis" | "Pausar o reanudar Ornis" |
| `console.task.pause` | "pause of Ornis" | "pausa de Ornis" |
| `console.task.resume` | "resuming Ornis" | "reanudación de Ornis" |
| `restore.other-folder` | "Folder on the computer of Ornis" | "Carpeta en la computadora de Ornis" |
| `restore.other-folder-hint` | "Type it as that computer names it. For example: {example}" | "Escríbala como la nombra esa computadora. Por ejemplo: {example}" |
| `restore.look-in-folder` | "Look for backups there" | "Buscar copias allí" |
| `restore.none-in-folder` | "There is no backup of Ornis in {folder}." | "No hay ninguna copia de Ornis en {folder}." |
| `restore.none-in-folder-hint` | "Write the folder that holds ornis-backups. If it is in the personal folder of somebody, or on a disk that is available only while somebody is signed in, copy ornis-backups to a folder such as {example} and write that one." | "Escriba la carpeta que contiene ornis-backups. Si está en la carpeta personal de alguien, o en un disco que solo está disponible mientras alguien tiene la sesión iniciada, copie ornis-backups a una carpeta como {example} y escriba esa." |
| `restore.none-kept` | "There is no backup in the backup folder. Choose another folder." | "No hay ninguna copia en la carpeta de copias. Elija otra carpeta." |
| `restore.file-of-archive` | "{size}. Kept before a restore, {moment}" | "{size}. Guardado antes de una restauración, {moment}" |
| `restore.continue` | "Check the backup" | "Comprobar la copia" |
| `restore.reading` | "Checking the backup" | "Comprobando la copia" |
| `restore.reading-hint` | "We read the whole file before anything changes. A large one takes several minutes." | "Leemos el archivo entero antes de cambiar nada. Uno grande tarda varios minutos." |
| `restore.camera-hint` | "Hold the sheet straight, with the code inside the picture." | "Sostenga la hoja derecha, con el código dentro de la imagen." |
| `restore.camera-stop` | "Stop the camera" | "Detener la cámara" |
| `restore.camera-picture` | "Picture of the camera" | "Imagen de la cámara" |
| `restore.camera-absent` | "This device has no camera that this page can use. Type the data." | "Este dispositivo no tiene una cámara que esta página pueda usar. Escriba los datos." |
| `restore.camera-refused` | "The browser did not give permission to use the camera. Allow it, or type the data." | "El navegador no dio permiso para usar la cámara. Permítalo o escriba los datos." |
| `restore.code-only-read` | "We read the check code. Now scan the earlier sheet, which has the key." | "Leímos el código de comprobación. Ahora escanee la hoja anterior, que tiene la clave." |
| `restore.pause` | "Nobody can use Ornis meanwhile. It takes about {minutes} minutes." | "Nadie puede usar Ornis mientras tanto. Tarda unos {minutes} minutos." |
| `restore.pause-unknown` | "Nobody can use Ornis meanwhile. It can take up to an hour." | "Nadie puede usar Ornis mientras tanto. Puede tardar hasta una hora." |
| `restore.title.running` | "Restoring the backup" | "Restaurando la copia de seguridad" |
| `restore.title.failed` | "The restore did not finish" | "La restauración no terminó" |
| `restore.as-before` | "Nothing changed: Ornis is as it was before." | "Nada cambió: Ornis está como antes." |
| `step.restore.request` | "Record the request" | "Anotar la petición" |
| `step.restore.row` | "Check the version" | "Comprobar la versión" |
| `step.restore.archive` | "Keep what there is now" | "Guardar lo que hay ahora" |
| `step.restore.state` | "Recover the data" | "Recuperar los datos" |
| `step.restore.address` | "Prepare the address" | "Preparar la dirección" |
| `step.restore.access` | "Review who can sign in" | "Revisar quién puede entrar" |
| `step.restore.try` | "Check the services" | "Comprobar los servicios" |
| `step.restore.open` | "Open Ornis" | "Abrir Ornis" |
| `restore.partial-title` | "Restore without keeping that part?" | "¿Restaurar sin guardar esa parte?" |
| `restore.partial-go` | "Restore without keeping it" | "Restaurar sin guardarla" |
| `restore.archive-kept` | "What was here before is kept in {file}." | "Lo que había antes está guardado en {file}." |
| `restore.not-given` | "These people were given something after that moment, and they do not have it now. Look at their role or invite them again." | "Estas personas recibieron algo después de ese momento y ahora no lo tienen. Revise su rol o invítelas de nuevo." |
| `restore.from-backup` | "This could not be read on this computer, so it came from the backup:" | "Esto no se pudo leer en esta computadora, así que vino de la copia:" |
| `restore.part.ornis` | "the settings of Ornis" | "los ajustes de Ornis" |
| `restore.part.record` | "the record" | "el registro" |
| `restore.part.authority` | "the certificate of the devices" | "el certificado de los dispositivos" |
| `restore.part.secrets` | "the internal keys" | "las claves internas" |
| `restore.part.provider` | "the sign-in" | "el inicio de sesión" |
| `restore.administrator.title` | "Who will manage Ornis?" | "¿Quién va a administrar Ornis?" |
| `restore.administrator.lead` | "Nobody who can sign in is an administrator now. Choose a person or create a new administrator." | "Ninguna persona que pueda entrar es administradora ahora. Elija a una persona o cree un administrador nuevo." |
| `restore.administrator.name-it` | "Make this person an administrator" | "Hacer administradora a esta persona" |
| `restore.undo` | "Undo the restore" | "Deshacer la restauración" |
| `restore.undo-hint` | "Go back to what was here on {moment}." | "Volver a lo que había aquí el {moment}." |
| `restore.undo-title` | "Undo the restore?" | "¿Deshacer la restauración?" |
| `restore.undo-sheet` | "The internal keys changed since then. Have the recovery sheet of that moment at hand." | "Las claves internas cambiaron desde entonces. Tenga a mano la hoja de recuperación de ese momento." |
| `restore.archive-delete` | "Delete that file" | "Eliminar ese archivo" |
| `restore.archive-delete-title` | "Delete what was kept before the restore?" | "¿Eliminar lo que se guardó antes de la restauración?" |
| `restore.archive-delete-effect` | "The restore can no longer be undone." | "La restauración ya no se podrá deshacer." |
| `restore.archive-deleted` | "File deleted." | "Archivo eliminado." |
| `people.registering` | "Has to register a device" | "Falta que registre un dispositivo" |
| `people.waits` | "Waits to manage Ornis again" | "Espera volver a administrar Ornis" |
| `people.confirm` | "Confirm as an administrator" | "Confirmar como administrador" |
| `people.confirm-title` | "Confirm {name} as an administrator?" | "¿Confirmar a {name} como administrador?" |
| `people.confirm-effect` | "{name} can manage Ornis again. Confirm it only after you speak in person or by phone." | "{name} podrá administrar Ornis de nuevo. Confírmelo solo después de hablar en persona o por teléfono." |
| `people.deactivate-title` | "Deactivate {name}?" | "¿Desactivar a {name}?" |
| `people.deactivate-effect` | "This person cannot sign in until you activate the account again. The open sessions end now." | "No podrá entrar hasta que usted active de nuevo la cuenta. Sus sesiones abiertas se cierran ahora." |
| `people.activate-title` | "Activate {name} again?" | "¿Activar de nuevo a {name}?" |
| `people.activate-effect` | "This person can sign in again, with the role that the list shows." | "Podrá entrar de nuevo, con el rol que muestra la lista." |
| `people.passkey` | "Passkey" | "Llave de acceso" |
| `people.passkey-unused` | "Not used yet" | "Todavía sin usar" |
| `people.no-passkey` | "This person has no passkey." | "Esta persona no tiene ninguna llave de acceso." |
| `people.administrators-keep` | "Keep them all" | "Mantenerlos a todos" |
| `people.administrators-kept` | "Review recorded." | "Revisión anotada." |
| `invite.mail` | "Mail address (optional)" | "Dirección de correo (opcional)" |
| `invite.mail-hint` | "If you give it, Ornis also sends the invitation there." | "Si la indica, Ornis también envía la invitación allí." |
| `invite.mail-wrong` | "Check the address: it has the form name@example.com" | "Revise la dirección: tiene la forma nombre@ejemplo.com" |
| `invitation.sent` | "We also sent it to {mail}." | "También la enviamos a {mail}." |
| `invitation.entered` | "{name} signed in to Ornis" | "{name} ya entró en Ornis" |
| `invitation.gone` | "This page no longer has the link. Ornis does not keep it: create another one." | "Esta página ya no tiene el enlace. Ornis no lo guarda: cree otro." |
| `invitation.expired` | "This link expired. Create another one." | "Este enlace venció. Cree otro." |
| `passkey.own` | "Your passkeys" | "Sus llaves de acceso" |
| `passkey.own-hint` | "To sign in from another device, or if this one fails." | "Para entrar desde otro dispositivo, o si este falla." |
| `passkey.beside` | "The page to register it is open beside this one." | "La página para registrarla está abierta al lado de esta." |
| `passkey.registered` | "Your new passkey is registered." | "Su llave de acceso nueva está registrada." |
| `folder.path` | "Folder" | "Carpeta" |
| `folder.path-empty` | "Type the folder." | "Escriba la carpeta." |
| `folder.absent-now` | "Not connected now." | "No está conectada ahora." |
| `folder.free` | "{size} free." | "{size} libres." |
| `backups.earlier-folder` | "The earlier backups are still in {folder}." | "Las copias anteriores siguen en {folder}." |
| `seals.in-folder` | "On, in {folder}" | "Activada, en {folder}" |
| `seals.no-stamp` | "None yet" | "Todavía ninguno" |
| `seals.one-silent` | "Saved. One of the two services did not answer: {service}. Ornis tries again by itself." | "Guardado. Uno de los dos servicios no respondió: {service}. Ornis lo intenta de nuevo solo." |
| `keys.sheet` | "To change the certificate of this installation, Ornis needs your recovery key." | "Para cambiar el certificado de esta instalación, Ornis necesita su clave de recuperación." |
| `keys.stops-unknown` | "Ornis stops meanwhile" | "Ornis se detiene mientras tanto" |
| `step.keys.stop` | "Stop the services" | "Detener los servicios" |
| `step.keys.change` | "Create and check the new keys" | "Crear y comprobar las claves nuevas" |
| `step.keys.sessions` | "End every session" | "Cerrar todas las sesiones" |
| `step.keys.backups` | "Change the keys of the backups" | "Cambiar las claves de las copias" |
| `step.keys.open` | "Open Ornis" | "Abrir Ornis" |
| `keys.still` | "This is left for you to change:" | "Esto queda por cambiar, y solo puede hacerlo usted:" |
| `keys.still.domain` | "The permission of your domain, in the server that manages it." | "El permiso de su dominio, en el servidor que lo administra." |
| `keys.still.company` | "The secrets of the applications, in the provider of your organization." | "Los secretos de las aplicaciones, en el proveedor de su organización." |
| `recovery-key.in-use` | "Show the key in use" | "Muestre la clave en uso" |
| `recovery-key.in-use-lead` | "With it we check that the change is yours. Nothing changes yet." | "Con ella comprobamos que el cambio es suyo. Todavía no cambia nada." |
| `recovery-key.lost.link` | "I have lost the key" | "Perdí la clave" |
| `recovery-key.lost.copy` | "Copy the command" | "Copiar la orden" |
| `recovery-key.lost.waiting` | "Waiting for that step" | "Esperando ese paso" |
| `recovery-key.lost.allowed` | "Allowed. Now you can create the new key." | "Permitido. Ya puede crear la clave nueva." |
| `recovery-key.lost.devices` | "Every device will have to install the new certificate." | "Cada dispositivo tendrá que instalar el certificado nuevo." |
| `recovery-key.gone` | "This page no longer has the new key, and that key was never in use. Create another one." | "Esta página ya no tiene la clave nueva, que nunca llegó a usarse. Cree otra." |
| `recovery-key.earlier-folders` | "The backups in {folders} are still there, and they open with the earlier key." | "Las copias de {folders} siguen ahí y se abren con la clave anterior." |
| `state.paused` | "Paused" | "En pausa" |
| `console.task.restore` | "restore of a backup" | "restauración de una copia" |
| `console.task.keys` | "rotation of the internal keys" | "cambio de las claves internas" |
| `console.task.recovery-key` | "rotation of the recovery key" | "cambio de la clave de recuperación" |
| `console.task.person` | "change of a person" | "cambio de una persona" |
| `address.open-stops` | "Ornis stops for about a minute." | "Ornis se detiene alrededor de un minuto." |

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
| `log.waiting` | a task of before still holds the lock; the start waits for it |
| `log.service-held` | the service {service} is held and did not start |
| `log.lines-lost` | {count} lines of the service {service} were lost |
