# Manual de NeoCat

[Volver al inicio](../README.md) · [Gentleman](gentleman.md) · [Pruebas](pruebas.md)

## Primera ejecución

Neo funciona en Linux y WSL2. Para trabajar cómodamente usa una terminal UTF-8 de 80 × 24 o mayor con 256 colores. A 120 × 34 se ve el gato grande, el editor y toda la barra de acciones. La vista mínima es de 25 × 10.

Desde una cuenta que tenga acceso al repositorio privado, clona el proyecto si todavía no lo tienes.

```sh
git clone https://github.com/NavaniBautista/neocat-rs.git
cd neocat-rs
cargo install --locked --path .
neo demo
```

Para compilar con voz instala Rust estable, CMake y las herramientas de compilación de C y C++. En Debian o Ubuntu, `build-essential` y `cmake` proporcionan estas últimas. La configuración de Cargo incluida usa las declaraciones de C distribuidas con `whisper-rs`. Si prefieres prescindir de Whisper, compila con `cargo install --locked --path . --no-default-features`.

El ejecutable se llama `neo`. `cargo install` lo deja normalmente en `~/.cargo/bin`. Puedes ejecutar `cargo run --locked -- demo` antes de instalar. El binario compilado es independiente de esta carpeta.

Si ya tienes una copia en `~/.local/bin/neo`, usa `type -a neo` para comprobar qué versión tiene prioridad en tu terminal. Para actualizar esa copia desde este repositorio, compila con `cargo build --release --locked` y luego usa `install -m 0755 target/release/neo ~/.local/bin/neo`.

## Preparar el modelo

Empieza con `neo doctor --sin-mic`. Verás qué recursos están disponibles. El diagnóstico normal no graba voz. `neo instalar` muestra dónde viviría tu archivo de configuración y `neo instalar --aplicar` lo crea si falta. Edita las claves de las secciones existentes en `~/.config/neo/neo.toml`.

### Qwen con llama.cpp

`auto` intenta primero la API local. Si falla la conexión, intenta abrir el GGUF mediante `llama-completion`. Un error devuelto por el servidor se muestra para que puedas corregirlo. Los pesos y los programas de inferencia se instalan por separado. Si tienes los recursos del proyecto anterior puedes reutilizar sus rutas.

```toml
[modelo]
motor = "auto"
nombre = "qwen3.6"
url = "http://127.0.0.1:8080/v1"
binario = "~/.local/opt/llama.cpp/current/llama-completion"
pesos = "~/models/qwen3.6-35b-a3b-mtp/Qwen3.6-35B-A3B-UD-Q4_K_M.gguf"
pensar = false
max_tokens = 4096
espera_seg = 420
limite_pasos = 12
```

| Selección | Cuándo usarla |
| --- | --- |
| `neo --modelo gguf` | Con un GGUF de Qwen y el programa `llama-completion`. El formato de instrucciones de este adaptador es ChatML. Carga el modelo por invocación, lo que añade latencia. |
| `neo --modelo servidor` | Con [llama-server](https://github.com/ggml-org/llama.cpp/blob/master/tools/server/README.md) o un servidor local compatible con `/v1/chat/completions` y llamadas a herramientas. Para diagnosticarlo, Neo consulta `/v1/models`. |
| `neo --modelo auto` | Para probar primero el servidor y disponer del GGUF local como respaldo. |
| `neo --modelo nvidia` | Cuando aceptas enviar consultas a NVIDIA a través de tu pasarela. Se configura por separado. |

Para probar el servidor sin instalar servicios usa otra terminal. Ajusta las dos rutas si instalaste [llama.cpp](https://github.com/ggml-org/llama.cpp) y los pesos en otro lugar. Se requiere una versión con estas opciones y memoria suficiente para el modelo elegido.

```sh
~/.local/opt/llama.cpp/current/llama-server \
  -m ~/models/qwen3.6-35b-a3b-mtp/Qwen3.6-35B-A3B-UD-Q4_K_M.gguf \
  --host 127.0.0.1 --port 8080 --alias qwen3.6 --jinja -c 32768
```

Si usas llama-swap, basta con que exponga el modelo en el nombre y URL de `[modelo]`. Neo no cambia tus servicios de usuario. Prueba `neo preguntar --solo-lectura "Lee Cargo.toml y dime el nombre del paquete"` desde esta carpeta.

**Ctrl+T** o `neo pensar cambiar` alternan el razonamiento local. `neo pensar bajo` desactiva la fase de razonamiento explícito. `neo pensar maximo` la habilita dentro de `max_tokens`. El servidor debe admitir esta opción. Una respuesta cortada por el límite se informa como incompleta.

### NVIDIA opcional

La pasarela debe escuchar en una dirección de bucle local. Los valores de partida son `http://127.0.0.1:4000/v1` y `nvidia/nemotron-3-ultra-550b-a55b` bajo `[nvidia]`, en las claves `url` y `nombre`. Neo busca la credencial de la pasarela en `NEO_NVIDIA_TOKEN` o `NEOCAT_NVIDIA_TOKEN`. Inyéctala con tu gestor de secretos. Evita ponerla en el repositorio, en los argumentos o en el archivo TOML.

Con la pasarela habitual en `http://127.0.0.1:4000/v1`, si faltan las variables, Neo puede reconocer `~/.config/nvidia/agent.env`. Solo tras autorizar el turno lee la asignación literal `ANTHROPIC_AUTH_TOKEN`. Requiere que el archivo sea de tu usuario, privado y sin enlaces. El archivo no se ejecuta. Usa `usar_archivo_local = false` en `[nvidia]` para desactivar esta vía. Una pasarela personalizada requiere `NEO_NVIDIA_TOKEN`. Si ya tienes `nvidia-gateway` instalado, inicia la pasarela por separado con `nvidia-gateway iniciar`.

**F2** abre el selector. Cambiar de motor no envía un mensaje. Antes de compartir la petición, Neo te muestra su texto y los turnos recientes del mismo modo remoto. También pide permiso antes de enviar cada resultado de herramienta. Los recuerdos locales, las skills seleccionadas y el plan no se adjuntan automáticamente a NVIDIA. El audio siempre se transcribe en el equipo.

## Usar la voz

La captura requiere [FFmpeg](https://www.ffmpeg.org/ffmpeg-devices.html#pulse) y una fuente PulseAudio o ALSA. En WSL2, comprueba la entrada de audio de WSLg y los permisos del micrófono en Windows. La transcripción utiliza [whisper.cpp](https://github.com/ggml-org/whisper.cpp) en CPU mediante `whisper-rs`. Los [modelos de Whisper](https://github.com/ggml-org/whisper.cpp/tree/master/models) deben ser compatibles con esa biblioteca.

```toml
[voz]
modelo = "~/models/whisper/ggml-large-v3-turbo-q5_0.bin"
rapido = "~/models/whisper/ggml-base-q5_1.bin"
vad = "~/models/whisper/ggml-silero-v6.2.0.bin"
backend = "auto"
fuente = "default"
canales = 1
canal = 1
segundos = 60
parciales = true
enviar = false
```

El modelo final es el único peso imprescindible para dictar. El rápido ofrece texto provisional cuando está disponible. Si existe el archivo VAD, Silero comprueba que haya voz. El canal se cuenta desde 1. Para el segundo canal de una entrada estéreo, usa `canales = 2` y `canal = 2`.

```sh
neo voz estado
neo voz pistas
neo voz probar
neo voz transcribir muestra.wav
```

`probar` abre el micrófono durante un segundo para medir el nivel. `transcribir` acepta un WAV PCM de 16 kHz y 16 bits de hasta diez minutos y escribe el texto en la salida estándar. Si necesitas convertir un audio propio, usa `ffmpeg -i grabacion.m4a -ac 1 -ar 16000 -c:a pcm_s16le muestra.wav`.

**F9** empieza y termina el dictado. **Shift+F9** cancela la captura o quita el último dictado intacto. Una edición posterior conserva el borrador. Por defecto revisas el texto antes de pulsar **Enter**. `/voz mandar` activa el envío tras una pausa solo con un modelo local, editor vacío e intacto y una frase normal de al menos tres palabras. Se excluyen los textos de varias líneas y los que empiezan con `/`, `!`, `>` o `$`. `/voz esperar` restaura la revisión. Desde otra sesión, con Neo cerrado en esa carpeta, también puedes usar `neo voz modo esperar`.
## Teclado y sesiones

| Acción | Control |
| --- | --- |
| Buscar un comando y completar el nombre | `/`, flechas y **Tab** |
| Ayuda, modelos y diferencias de Git | **F1**, **F2**, **F4** |
| Enviar o añadir una línea | **Enter** o **Alt+Enter**. También **Ctrl+J** para una línea |
| Mover el cursor, borrar una palabra y limpiar | Flechas, **Ctrl+W** y **Ctrl+U** |
| Recuperar un mensaje anterior | **↑** al principio del borrador |
| Leer el historial o una propuesta larga | **RePág** y **AvPág**, o rueda del ratón |
| Alternar consulta y edición para el modelo | **Ctrl+R** |
| Cambiar el razonamiento local | **Ctrl+T** |
| Mostrar u ocultar al gato | **Ctrl+G** o **Ctrl+B** seguido de **G** |
| Darle un mimo | **Ctrl+P**, `/mimos` o clic en Neo |
| Detener, cerrar una vista o rechazar | **Esc** |
| Salir con el editor vacío | **Ctrl+D** o `/salir` |

El editor reconoce caracteres compuestos, saltos de línea y pegado delimitado en terminales compatibles. Si la terminal intercepta un atajo, usa el comando equivalente o un control visible. Con el ratón activado, muchas terminales permiten seleccionar texto si mantienes **Shift**.

El historial vuelve al abrir la misma carpeta. `/nueva` archiva los turnos completados. `/sesiones` muestra sus identificadores y `/retomar ID` recupera una conversación. Las notas, preferencias y el objetivo activo pertenecen a la carpeta. `/recordar texto` conserva una decisión, `/memoria término` la busca y `/olvidar 2` quita la segunda nota de la memoria local.

![Conversación con la versión compacta de Neo tras aprobar la edición](resultado.svg)

`neo tmux` abre o retoma una sesión por carpeta en el servidor aislado `tmux -L neo`. `neo tmux --modelo gguf --sin-animacion` aplica las dos preferencias al crear una sesión. Una sesión que ya estaba abierta conserva su estado. Puedes desprenderte con **Ctrl+B** y luego **D**. El modo directo funciona sin tmux. Una sola sesión a la vez administra las escrituras de cada carpeta. Desde otra terminal, en el mismo directorio, consulta o cancela la actividad.

```sh
neo estado --json
neo eventos --json
neo parar
neo parar --todas
```

`eventos` informa de cambios de estado por sondeo y termina con **Ctrl+C**. Puede omitir transiciones muy breves. `parar` pide cancelar el turno o la captura actual y conserva las ediciones ya guardadas. **Esc** hace lo mismo en la conversación. Una inferencia de voz ya iniciada puede seguir ocupando CPU hasta terminar aunque se descarte su respuesta.

### Desde un script

```sh
neo -C ./mi-proyecto preguntar --solo-lectura "¿Dónde están las pruebas?"
neo revisar
neo revisar --probar
neo revisar "Revisa src/lib.rs y cita las líneas con riesgo de regresión"
neo cambios
neo sesiones
neo memoria fechas
```

`preguntar` pasa a consulta si rediriges la entrada, la salida o el diagnóstico. También puedes forzar el modo con `--solo-lectura`. El modelo en consulta solo puede listar, leer y buscar texto. Un comando explícito como `/probar` es una petición separada y vuelve a pedir permiso. `revisar` realiza un turno independiente, sin conversaciones anteriores, notas ni contexto de Engram.

Sin argumentos, `neo revisar` o `/revisar` prepara una revisión local de los cambios rastreados por Git dentro de la carpeta abierta. Incluye tanto el índice como las diferencias sin preparar. El filtro excluye nombres protegidos antes de solicitar el parche. Los archivos nuevos sin preparar quedan fuera. Para parches mayores de 22 000 bytes o de más de 160 rutas por grupo, acota la revisión con una pregunta concreta. La petición guardada es un resumen de la acción. La respuesta del modelo puede citar fragmentos del parche.

Para un proyecto en Rust, `neo revisar --probar` o `/revisar --probar` propone ejecutar `cargo test --locked`. Si aceptas, Neo compara de nuevo el parche después de las pruebas y muestra la salida del comando separada del análisis del modelo local. Las salidas largas se recortan. Si Cargo falla, el comando de Neo también termina con error. La revisión por sí sola es estática y el modelo puede equivocarse.

## Datos y permisos

### Lo que puede cambiar Neo

Las herramientas de archivos operan dentro de la carpeta abierta, con rutas relativas. Leen texto UTF-8 de hasta 256 KiB. Se omiten enlaces, archivos con varios enlaces físicos, carpetas de compilación, archivos ocultos salvo excepciones explícitas y nombres comunes de credenciales. Los filtros de [workspace.rs](../src/workspace.rs) no detectan todos los secretos posibles. Abre una carpeta de proyecto concreta.

Para editar, el fragmento original debe ser único. Neo presenta la diferencia, solicita **Ctrl+Y** y vuelve a comparar el archivo antes de guardarlo. **N** o **Esc** rechazan la propuesta. Una respuesta de voz, un clic o un **Enter** no autorizan. La lista de deshacer conserva hasta 20 ediciones nativas con sus textos completos. Un cambio de un programa externo requiere sus propias herramientas de recuperación.

`/probar` propone `cargo test --locked`. El agente también puede proponer otros ejecutables con una lista de argumentos. Lee el programa y los parámetros. **Los comandos y los servidores MCP se ejecutan con tus permisos de usuario.** Pueden acceder a la red, leer archivos externos y lanzar subprocesos. Neo limita el entorno heredado y el tiempo de ejecución. Estos límites no aíslan un programa del sistema operativo.

### Qué puede salir del equipo

- La inferencia local usa un ejecutable o la API de bucle local que configures. Comprueba a dónde reenvía las solicitudes ese servicio.
- NVIDIA usa una pasarela local que las reenvía a la nube. Elegir este motor requiere una decisión expresa antes de compartir datos.
- `/web https://doc.rust-lang.org/book/` solicita una página. `/web libro de Rust` envía una consulta a DuckDuckGo Lite. El sitio verá tu IP, la ruta y sus parámetros. Evita datos personales y código privado en búsquedas.
- `/internet pregunta` solicita permiso por solicitud. `/internet automatico` autoriza lecturas en los dominios que hayas indicado. `/internet apagado` elimina esa herramienta del modelo. También puedes usar `neo internet` desde la línea de comandos.
- Las consultas web del modelo se ofrecen únicamente en edición local. La preferencia de web no controla la pasarela de NVIDIA, los comandos autorizados, los servidores MCP, las descargas de instalación ni las conexiones que hagan las integraciones externas.
- El lector web usa [curl](https://curl.se/docs/manpage.html) sobre HTTPS, comprueba el dominio exacto y admite texto de hasta 1 MiB. No sigue redirecciones ni ejecuta JavaScript. La extracción de HTML es básica. Una página dinámica o un sitio que bloquee el cliente puede no devolver texto útil.

```toml
[web]
modo = "pregunta"
dominios = ["doc.rust-lang.org", "docs.rs", "lite.duckduckgo.com"]
```

### Archivos locales

| Ubicación habitual | Contenido |
| --- | --- |
| `~/.config/neo/neo.toml` | Preferencias generales y programas opcionales |
| `~/.local/state/neo/proyectos/<clave>/diario.json` | Conversaciones, notas, objetivos, preferencias de carpeta y ediciones recientes |
| `~/.local/state/neo/proyectos/<clave>/raiz` | Ruta canónica que identifica la carpeta |
| `~/.local/state/neo/herramientas` | Instalaciones opcionales con versión propia |

Neo usa `XDG_CONFIG_HOME` y `XDG_STATE_HOME` si son rutas absolutas. `NEO_HOME=/ruta/privada` reúne `neo.toml` y `datos/` bajo esa ruta. Resulta útil para ensayar desde cero. Cambiar la ubicación física del proyecto cambia su clave. La información se almacena en texto legible, con permisos privados para directorios y archivos nuevos. La memoria externa tiene su propio almacenamiento. Excluye esas carpetas de cualquier sincronización pública.

### Movimiento y color

```toml
[ui]
reduced_motion = true
sin_raton = false
campana = false
```

`/movimiento` cambia la animación durante la sesión. `neo --sin-animacion` arranca con poses quietas. `NO_COLOR=1 neo` utiliza un gato de texto y conserva las etiquetas de estado. Puedes desactivar la captura de ratón si prefieres la selección nativa.
