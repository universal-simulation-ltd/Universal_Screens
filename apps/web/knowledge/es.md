Universal Screens knowledge base, Spanish. Same articles, ids and order as en.md; see en.md for the format. The app's interface is in English, so the names of its buttons and menus are kept as they appear on screen.

---
id: what-is-screens
group: Lo básico
title: ¿Qué es Universal Screens?
summary: Un teléfono o un navegador como mando, panel táctil, espejo, control remoto o pantalla adicional para tu ordenador.
---
Universal Screens permite que otro dispositivo use la pantalla, el ratón y el teclado de tu ordenador. Tiene dos partes.

- **El host** se ejecuta en el ordenador al que quieres acceder: un Mac, un PC con Windows o un equipo con Linux. Muestra un código QR y un PIN de 4 dígitos, y solo acepta conexiones mientras su ventana está abierta.
- **Un cliente** es desde donde te conectas tú: la aplicación para el teléfono o un navegador web en otro dispositivo.

## Qué puedes hacer con él

- **Clicker:** un mando de presentaciones con botones de siguiente, anterior y pantalla en negro, y vistas previas de tus diapositivas.
- **Trackpad:** usa el teléfono como panel táctil para mover el puntero, tocar y desplazarte.
- **Mirror:** mira la pantalla del ordenador, sin controlarla.
- **Remote control:** mira la pantalla y contrólala con el ratón y el teclado.
- **Second screen:** usa el teléfono como pantalla adicional. En Windows, esto requiere un controlador de pantalla virtual instalado en el PC.

La aplicación para el teléfono ofrece los cinco. El cliente de navegador ofrece Remote control, Mirror y Clicker.

---
id: connecting
group: Lo básico
title: ¿Cómo me conecto a mi ordenador?
summary: Escanea el código QR, elige un ordenador cercano o escribe su dirección y su PIN.
---
Inicia primero el host en el ordenador. Tu dispositivo y el ordenador deben estar en la misma red, salvo que uses un código remoto (véase más abajo).

## Escanear el código QR

En la aplicación para el teléfono, toca **Scan to connect** y apunta la cámara al código QR de la ventana del host. El código contiene la dirección del ordenador y su PIN, así que no tienes que escribir nada. También puede contener la red Wi-Fi del ordenador: en Android 10 o posterior, la aplicación pide entonces unirse a esa red, y Android muestra antes su propio aviso de confirmación.

## Ordenadores cercanos

Mientras la pantalla de conexión está abierta, la aplicación para el teléfono muestra los hosts que encuentra en tu red. Toca uno y escribe su PIN, que el host muestra en su ventana.

## Escribirlo a mano

En la aplicación para el teléfono, **Advanced** tiene campos para la dirección del host (por ejemplo, 192.168.1.20:9000) y su PIN. El cliente de navegador los pide en su página principal.

## Equipos guardados

Cada equipo al que te conectas queda guardado, así que la próxima vez basta con un toque. En la aplicación para el teléfono puedes cambiar el nombre de un equipo guardado, ocultarlo o eliminarlo, y **Remember next time?** te ahorra elegir el modo.

## Desde otra red

**Advanced ▸ Remote access** en la ventana del host (Mac, Windows o Linux) te da un código. Introdúcelo en el cliente de navegador en **Remote (across networks)**, junto con el PIN del host. La conexión pasa por el servidor de retransmisión de UNI·SIM, así que habrá más retardo que en tu propia red.

---
id: the-pin
group: Cómo funciona
title: ¿Para qué sirve el PIN?
summary: Vincula un dispositivo con el host la primera vez. Permite la conexión fácil y el dispositivo vuelve sin él.
---
Un dispositivo necesita el PIN de 4 dígitos del host la primera vez que se conecta. Al escanear el código QR, se rellena solo.

El PIN demuestra que tu dispositivo puede entrar, y al conectar nunca se envía. La única excepción es escanear el código QR de un host de la versión 0.8 o anterior con un teléfono que no tiene la aplicación: lo explica el artículo sobre lo que sale de tu red. Una vez vinculado un dispositivo, el dispositivo y el host se recuerdan mutuamente. El ordenador pregunta entonces **Allow easy connect?** Si dices que sí, ese dispositivo vuelve a conectarse sin el PIN a partir de entonces, aunque el PIN cambie. Si eliges **Not now**, necesitará el PIN cada vez. El artículo sobre el cifrado explica cómo.

## Un PIN nuevo cada vez

Salvo que elijas uno propio, el host genera un PIN nuevo cada vez que se inicia, con el generador seguro de números aleatorios del ordenador. En un Mac o un PC con Windows, **Actions ▸ Regenerate PIN** elige uno nuevo al instante.

## Elegir el tuyo

Los dispositivos con conexión fácil vuelven a conectarse sin PIN de todos modos. Un PIN propio te resulta útil si quieres vincular dispositivos nuevos sin leer uno nuevo en la pantalla, y para las aplicaciones de la versión 0.3 y anteriores, que siguen necesitando el PIN actual cada vez. Se fija con **Actions ▸ Use my own PIN** en un Mac o un PC con Windows, o en **Settings** en Linux. Está desactivado de forma predeterminada. No se admite 0000, porque en la conexión significa «sin PIN». Un PIN que elegiste tú sigue funcionando hasta que lo cambies, para cualquiera que lo conozca.

## Dispositivos vinculados

**Actions ▸ Paired devices** en un Mac o un PC con Windows, o en **Settings** en Linux, muestra los dispositivos vinculados con el ordenador. Una marca indica conexión fácil: quita la marca de un dispositivo y volverá a necesitar el PIN. **Forget all paired devices** hace que todos ellos tengan que volver a introducir el PIN. Hazlo si pierdes un teléfono u ordenador vinculado, o si ya no es tuyo. Cada vez que un dispositivo se conecta con conexión fácil, el ordenador lo indica en su ventana y, en un Mac o un PC con Windows, también con una notificación. Haz clic en **Manage paired devices**, o en la notificación, para abrir esta lista.

Mientras un dispositivo tenga conexión fácil, cerrar la ventana en un Mac o un PC con Windows mantiene el host en marcha (en el Dock en un Mac, minimizado en la barra de tareas en Windows), y se inicia cuando inicias sesión en el ordenador, para que tu teléfono pueda conectarse en cualquier momento. Dos interruptores en **Paired devices** desactivan cada una de esas opciones. En Linux funciona igual, con la ventana minimizada.

## Intentos erróneos

Los tres primeros PIN erróneos seguidos no tienen consecuencias, para que una errata no te deje fuera. A partir de ahí, el host deja de aceptar conexiones durante 1 segundo, luego 2, y así duplicando hasta 5 minutos. El PIN correcto pone el contador a cero, igual que una hora sin errores. La pausa se aplica a todos: mientras alguien siga probando, tus propios dispositivos también tendrán que esperar.

## Quién lo tiene

Cualquiera que tenga el PIN, o una foto del código QR, puede vincular un dispositivo y controlar el ordenador. Solo tú puedes permitir la conexión fácil, desde el ordenador, así que un dispositivo que no hayas permitido necesitará el PIN de nuevo la próxima vez. Después de compartir tu pantalla con alguien, genera un PIN nuevo y olvida los dispositivos vinculados que no reconozcas.

---
id: encryption
group: Cómo funciona
title: ¿Está cifrada la conexión?
summary: Sí, de extremo a extremo. Al conectar, tu PIN nunca se envía, y una grabación de la conexión no sirve para averiguarlo.
---
Sí. En cuanto tu dispositivo llega al host, ambos realizan un intercambio inicial del Noise Protocol Framework, un diseño publicado para conexiones cifradas. Todo lo que viene después viaja dentro del túnel cifrado: la imagen de la pantalla, y tus pulsaciones de teclas y el texto.

## Qué papel tiene el PIN

La primera vez que un dispositivo se conecta, se vincula con el host mediante el PIN. La vinculación usa SPAKE2, un intercambio de claves autenticado por contraseña: cada lado incorpora el PIN a un intercambio de claves nuevo, de modo que ambos pueden demostrar que conocen el mismo PIN sin enviarlo, ni nada que se pueda calcular solo a partir del PIN. Quien grabe la conexión no puede usar la grabación para adivinar el PIN. Quien pruebe en directo tiene un intento por conexión, y la pausa del host tras los PIN erróneos limita esos intentos.

Durante la vinculación, el host y el dispositivo intercambian claves permanentes y se recuerdan mutuamente. Una vez que permites la conexión fácil, las conexiones posteriores usan esas claves en lugar del PIN, así que el dispositivo vuelve a conectarse sin él, y quien no tenga una de esas claves no puede interponerse en la conexión. Además, cada conexión crea claves nuevas de un solo uso, así que una grabación sigue siendo ilegible aunque una clave o el PIN lleguen a conocerse más tarde.

## A través del servidor de retransmisión

Con un código remoto, la conexión pasa por el servidor de retransmisión de UNI·SIM. El navegador y el host siguen cifrando de extremo a extremo, así que el servidor solo reenvía datos cifrados que no puede leer.

## Versiones anteriores

La versión 0.3 y las anteriores se vinculaban de otra forma, con una clave calculada solo a partir del PIN. Quien grabara una de esas conexiones podía probar los 10 000 PIN con la grabación y encontrar el tuyo. Los hosts actuales siguen dejando entrar a esas aplicaciones antiguas, para que nada deje de funcionar, y registran una advertencia cuando se conecta una. Actualízalas.

Una aplicación actual para el teléfono o el ordenador nunca vuelve al método antiguo: si el host es de la versión 0.3 o anterior, te pide que lo actualices. El cliente de navegador solo usa el método antiguo cuando el host indica que no puede hacer otra cosa, lo dice en el registro de la sesión y nunca lo hace con un host con el que ya se haya vinculado antes con el método actual. Las versiones anteriores al cifrado se conectan sin él, y el registro también lo dice.

## Para quien le interese la parte técnica

La vinculación ejecuta SPAKE2 (grupo Ed25519) sobre el PIN y después Noise_XXpsk0_25519_ChaChaPoly_BLAKE2s, con una clave derivada del resultado de SPAKE2 como clave precompartida. La reconexión ejecuta Noise_XX_25519_ChaChaPoly_BLAKE2s con las claves recordadas. La versión 0.3 y las anteriores usaban Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s, con una clave derivada del PIN como clave precompartida.

---
id: what-leaves-your-network
group: Privacidad y seguridad
title: ¿Qué sale de tu red?
summary: Tu pantalla solo va al dispositivo que emparejaste. Esto es todo lo demás, y adónde va.
---
Tu pantalla nunca se sube a UNI·SIM. En tu propia red, va directamente del host al dispositivo que emparejaste, y a ningún otro sitio.

## Lo que se queda en tu red

- La imagen de la pantalla, tus pulsaciones de teclas y lo que haces con el ratón o al tocar.
- El anuncio del host a los dispositivos cercanos, que lleva su nombre y su puerto para que los teléfonos de la misma red puedan mostrarlo.
- La lista de conexiones recientes del host, que puedes borrar desde su menú Actions.

## Lo que va a UNI·SIM, y cuándo

- **Tu Universal ID, si inicias sesión.** El artículo sobre el inicio de sesión detalla exactamente qué se guarda.
- **El acceso remoto.** Una sesión con código remoto pasa por el servidor de retransmisión de UNI·SIM. Está cifrada de extremo a extremo, así que el servidor no puede leerla.
- **Cast to a browser screen.** Cuando la aplicación para el teléfono controla así una pestaña del navegador, sus órdenes de panel táctil y de mando pasan por el mismo servidor. Van protegidas por el camino, pero no están cifradas de extremo a extremo. No se envía ninguna imagen de tu pantalla.
- **Un recuento diario de aperturas, solo desde el cliente de navegador.** La primera vez que usas el cliente de navegador en un día, suma uno a un recuento anónimo de cuántas veces se abre Screens ese día, como hace cada aplicación web de la suite. No lleva ningún identificador, nunca tu cuenta, ni nada sobre tu pantalla, tu PIN o tus ordenadores. Las aplicaciones para el teléfono y el host no envían ningún recuento.

En una red sin conexión a Internet no se envía nada de esto, y Screens funciona exactamente igual.

## Escanear con la cámara del teléfono

El código QR del host es una dirección web. Si lo escaneas con la cámara del propio teléfono y la aplicación no está instalada, el navegador abre esa página, y el sitio web recibe la dirección local del host. Si el host es de la versión 0.8 o anterior, también recibe el PIN. A partir de la versión siguiente, el PIN va en la parte de la dirección que los navegadores nunca envían. Una contraseña Wi-Fi, si el código la incluye, siempre ha ido en esa parte.

---
id: signing-in
group: Privacidad y seguridad
title: ¿Para qué sirve iniciar sesión?
summary: Es opcional. Con la sesión iniciada, puedes elegir sincronizar tus equipos guardados, pero nunca tus PIN.
---
Para conectarte a tus equipos no hace falta ninguna cuenta. Iniciar sesión con tu Universal ID permite que un teléfono o navegador nuevo ya conozca tus equipos, pero solo si tú decides sincronizarlos.

## Qué se sincroniza

La sincronización está desactivada hasta que marques **Sync saved computers to my account** en la ventana de inicio de sesión de la aplicación para Android o del cliente de navegador. Iniciar sesión por sí solo no envía ninguno de tus equipos. Una vez activada, de cada equipo guardado se envía:

- su dirección en tu red
- el nombre y el sistema operativo del propio equipo
- el nombre que le pusiste, si lo hay
- cuándo te conectaste por última vez

Si eliminas un equipo guardado con la sincronización activada, también se elimina de tu cuenta. Si desmarcas la casilla, la sincronización se detiene y tus equipos guardados se eliminan de tu cuenta; se quedan en el dispositivo.

## Qué no

- **El PIN.** Al iniciar sesión y sincronizar nunca se envía, ni siquiera cifrado. La aplicación para el teléfono lo guarda en el teléfono con cada equipo. El cliente de navegador no lo guarda en absoluto. Lo que un dispositivo sí conserva tras la vinculación es su propia clave y las claves de los ordenadores con los que se ha vinculado, para volver a conectarse sin el PIN. Se quedan en el dispositivo.
- En la aplicación para el teléfono, el modo elegido y si ocultaste un equipo se quedan en el teléfono.
- Nada sobre tu pantalla.

## En el ordenador

El host inicia sesión solo para identificarte. No tiene una lista de equipos que sincronizar, porque él mismo es el equipo: sus conexiones recientes pertenecen a ese ordenador, no a ti. El host no envía ningún recuento de usuarios ni datos de uso.

## Dónde se crean las cuentas

Screens solo puede iniciar sesión en un Universal ID que ya exista. Puedes crear uno, gratis, en app.unisim.co.uk, de modo que un correo mal escrito nunca crea una cuenta por error.

---
id: email-code-sign-in
group: Privacidad y seguridad
title: ¿Por qué no hay «Iniciar sesión con Google»?
summary: Screens inicia sesión con un código enviado a tu correo, el único método que funciona en todos los clientes.
---
Para iniciar sesión, escribes tu dirección de correo, recibes un código de 6 dígitos y lo escribes. No hay contraseña.

## Por qué no Google

El cliente de navegador se abre desde un equipo de tu propia red, con una dirección http:// sin cifrar. No puede ser de otro modo: los navegadores impiden que una página segura https:// abra el tipo de conexión local que el cliente usa para llegar al host. Google solo permite su inicio de sesión en direcciones web seguras registradas con antelación, y una dirección de la red de tu casa o de tu oficina nunca puede ser una de ellas. Por eso Screens usa el código por correo en todas partes: en la aplicación para el teléfono, en el navegador y en el ordenador.

## Después de iniciar sesión

Seguirás con la sesión iniciada en ese dispositivo hasta que la cierres. Si la sesión ya no puede renovarse, por ejemplo porque se eliminó la cuenta, la aplicación la cierra en ese dispositivo. La conexión a tus equipos nunca depende de ello.

---
id: saved-computers-file
group: Privacidad y seguridad
title: ¿Cómo paso mis equipos guardados a otro dispositivo?
summary: Inicia sesión y sincronízalos, o guárdalos en un archivo y ábrelo en el otro dispositivo. El archivo nunca contiene tus PIN.
---
Hay dos maneras, y las dos son opcionales. Con la sesión iniciada con tu Universal ID, puedes sincronizarlos entre tus dispositivos; el artículo sobre iniciar sesión explica qué se guarda. O, sin ninguna cuenta, llevarlos tú mismo, en un archivo.

## Cómo

1. En el dispositivo que los tiene, elige **Save saved computers to a file**. En la aplicación para Android está en Advanced; en el cliente de navegador, debajo de las conexiones guardadas.
2. Lleva el archivo al otro dispositivo como prefieras: por correo electrónico, en una unidad en la nube o en una memoria USB.
3. En el otro dispositivo, elige **Open a file of saved computers** y selecciona el archivo.

Al abrir un archivo se añaden los equipos que aún no tienes. Un equipo que ya tienes conserva tu copia, salvo que la del archivo se haya usado más recientemente. No se elimina nada. La aplicación para Android y el cliente de navegador abren los archivos la una del otro.

## Qué contiene el archivo

De cada equipo guardado:

- su dirección en tu red
- el nombre y el sistema operativo del propio equipo
- el nombre que le pusiste, si lo hay
- cuándo te conectaste por última vez

## Qué no

- **El PIN.** Nunca está en el archivo, ni siquiera cifrado. La aplicación para el teléfono lo guarda en el teléfono con cada equipo. El cliente de navegador no lo guarda en absoluto. Lo que un dispositivo sí conserva tras la vinculación es su propia clave y las claves de los ordenadores con los que se ha vinculado, para volver a conectarse sin el PIN. Se quedan en ese dispositivo, así que la primera vez que te conectes desde el nuevo tendrás que escribir el PIN o escanear el código del host.
- En la aplicación para el teléfono, el modo elegido y si ocultaste un equipo se quedan en el teléfono.
- Nada sobre tu pantalla.

Aun así, el archivo enumera las direcciones de equipos de tu red, así que guárdalo en un lugar privado.

## En el ordenador

El host no tiene nada que pasar: sus conexiones recientes pertenecen a ese ordenador, no a ti. No envía ningún recuento de usuarios ni datos de uso.
