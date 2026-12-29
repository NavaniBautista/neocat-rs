# Manual de NeoCat

[Volver al inicio](../README.md) · [Gentleman](gentleman.md) · [Pruebas](pruebas.md)

## Primera ejecución

Neo funciona en Linux, WSL2 y Windows. Para trabajar cómodamente usa una terminal UTF-8 de 80 × 24 o mayor con 256 colores. A 120 × 34 se ve el gato grande, el editor y toda la barra de acciones. La vista mínima es de 25 × 10.

Si ya tienes un ejecutable, ve a [la configuración automática](#configuración-automática). Si prefieres compilar, instala Rust estable (1.94 o posterior) y las herramientas de tu plataforma.

- **Linux o WSL2.** Para la voz necesitas CMake y un compilador de C y C++. En Debian y Ubuntu instala `build-essential`, `cmake` y `libclang-dev`. En Linux x86-64 sin libclang puedes usar `export WHISPER_DONT_GENERATE_BINDINGS=1` antes de compilar. También puedes ejecutar `cargo --config .cargo/linux-sin-clang.toml build --release --locked`.
- **Windows.** Usa Rust MSVC, las herramientas de C++ de Visual Studio con Windows SDK, CMake y LLVM. La versión con voz genera los tipos de C de Windows con libclang. Si hace falta, indica la carpeta de `libclang.dll` con `$env:LIBCLANG_PATH = 'C:\Program Files\LLVM\bin'`. Deja `WHISPER_DONT_GENERATE_BINDINGS` sin definir en Windows.
- **Sin voz.** Con la cadena de Rust y el enlazador del sistema, añade `--no-default-features` al comando de instalación para prescindir de Whisper, CMake y LLVM.

Desde una cuenta que tenga acceso al repositorio privado, clona el proyecto si todavía no lo tienes.

```sh
git clone -b feat/neo-automatico https://github.com/NavaniBautista/neocat-rs.git
cd neocat-rs
cargo install --locked --path .
neo demo
```

El ejecutable se llama `neo` o `neo.exe`. `cargo install` lo deja normalmente en `~/.cargo/bin`. Puedes ejecutar `cargo run --locked -- demo` antes de instalar. El binario compilado es independiente de esta carpeta.

Si ya tienes una copia en `~/.local/bin/neo`, usa `type -a neo` para comprobar qué versión tiene prioridad en tu terminal. Para actualizar esa copia desde este repositorio, compila con `cargo build --release --locked` y luego usa `install -m 0755 target/release/neo ~/.local/bin/neo`.

## Configuración automática

Entra a la carpeta de tu proyecto. Si tienes un ejecutable suelto, usa su ruta en lugar de `neo`, por ejemplo `.\neo.exe` en PowerShell o `./neo` en Bash. Los [paquetes de GitHub Actions](https://github.com/NavaniBautista/neocat-rs/actions/workflows/pruebas.yml?query=branch%3Afeat%2Fneo-automatico) se descargan como ZIP. Extrae el archivo completo. En Linux marca el ejecutable con `chmod +x ./neo`. En Windows puedes usar `Configurar-Neo.cmd` para ver y aplicar la instalación desde el ZIP.

Si `paquetes-neo` está junto al ejecutable, Neo verifica e instala esas copias sin descargar nada. Si falta una de ellas, informa cuál. La opción `--desde` tiene prioridad. Si ya tienes el binario instalado, puedes entrar a la carpeta extraída y ejecutar `neo instalar --automatico --desde ./paquetes-neo --aplicar`.

```sh
neo instalar --automatico
neo instalar --automatico --aplicar
neo automatico activar
neo automatico
neo permisos
neo web https://doc.rust-lang.org/book/
neo doctor --sin-mic
```

El primer comando muestra las rutas y las versiones sin instalar. El segundo descarga y verifica los [paquetes de Gentleman](gentleman.md#instalar-solo-lo-que-necesites). Si falta el TOML, crea una configuración con seguimiento, Engram y web automática para las carpetas sin preferencias propias. Respeta un TOML existente. Si la primera instalación en línea crea la configuración y falla alguna descarga, Neo la vuelve a intentar una sola vez al abrir una sesión interactiva local con las tres funciones activas. Puedes ejecutar la instalación de nuevo sin reemplazar las herramientas ya presentes.

`neo automatico activar` guarda tu elección solo para esta carpeta. `neo automatico local` conserva los planes y el resumen local, y apaga la web y Engram. `neo automatico apagar` detiene las tres funciones sin borrar notas, planes o sesiones. `neo internet` controla la web por separado. Los mismos controles están en el chat como `/automatico` y `/internet`. Ningún cambio de modo amplía los permisos de archivos o comandos.

## Windows y WSL2

Si tu modelo y tu historial ya viven en Linux, puedes trabajar con archivos de Windows desde WSL2. Estas dos formas abren la misma carpeta en una instalación habitual.

```sh
neo -C 'C:\Proyectos\Mi app' permisos
neo -C '/mnt/c/Proyectos/Mi app'
```

Neo usa `wslpath` para traducir la unidad. Elige una carpeta concreta que exista y [a la que tu cuenta tenga acceso](https://learn.microsoft.com/en-us/windows/wsl/file-permissions). Desde PowerShell puedes llamar a la distribución predeterminada con el [lanzador del repositorio](../windows/neo.ps1) o con `wsl.exe`. En el último ejemplo sustituye `usuario` por tu usuario de Linux.

```powershell
.\windows\neo.ps1 -C 'C:\Proyectos\Mi app' permisos
.\windows\neo.ps1 -C 'C:\Proyectos\Mi app'
wsl.exe --exec /home/usuario/.local/bin/neo -C 'C:\Proyectos\Mi app'
```

Si prefieres la versión nativa de Windows, abre PowerShell en la carpeta donde extrajiste el ejecutable.

```powershell
.\neo.exe instalar --automatico --aplicar
.\neo.exe -C 'C:\Proyectos\Mi app' automatico activar
.\neo.exe -C 'C:\Proyectos\Mi app' permisos
.\neo.exe -C 'C:\Proyectos\Mi app'
```

La versión nativa usa carpetas de unidades locales. Guarda sus datos en `%LOCALAPPDATA%\NeoCat`. La instalación de WSL2 tiene sus propios datos en Linux. Usar el lanzador de WSL mantiene el historial de Linux en las dos terminales. Cada sistema necesita acceso al servidor o al modelo que elijas. Los paquetes de Neo no incluyen pesos.

Para ver el retrato con más detalle, abre tu distribución de WSL2 directamente en [Windows Terminal con soporte para Sixel](https://devblogs.microsoft.com/commandline/windows-terminal-preview-1-22-release/). Ejecuta `neo demo` y pulsa **F3**. Prueba **Ctrl+P** o haz clic en Neo para acariciarlo. **Esc** te devuelve al chat con tu borrador intacto.

Si solo ves bloques en una terminal compatible, prueba `env -u NO_COLOR NEO_SIXEL=1 neo demo` fuera de tmux. Para usar siempre los bloques de color en una sesión, inicia con `NEO_SIXEL=0 neo`.

## Preparar el modelo

Empieza con `neo doctor --sin-mic`. Verás qué recursos están disponibles. El diagnóstico normal no graba voz. `neo instalar` muestra dónde viviría tu archivo de configuración y `neo instalar --aplicar` lo crea si falta con la web en modo pregunta y sin seguimiento automático. Edita las claves de las secciones existentes en `~/.config/neo/neo.toml` o `%LOCALAPPDATA%\NeoCat\neo.toml`. En Windows puedes escribir `binario = 'C:\Modelos\llama-completion.exe'` y la ruta de tus pesos con comillas simples.

### Si Windows se reinicia al enviar un mensaje

Guarda tu trabajo. Evita repetir el fallo. En la sección `[modelo]` de tu `neo.toml`, añade `modo_local = "pausa"` y vuelve a abrir Neo. La pausa se aplica a todos los proyectos de esta instalación, incluso si eliges un motor local con **F2** o `--modelo`. El chat conserva el borrador en el editor mientras está abierto. Siguen disponibles `/plan`, `/memoria`, `/cambios` y `neo demo`.

En Windows o WSL2, ejecuta `neo doctor --windows` en la terminal. Usa Windows PowerShell para leer los últimos [eventos 1001 y 41 de Sistema](https://learn.microsoft.com/es-es/troubleshoot/windows-server/performance/troubleshoot-unexpected-reboots-system-event-logs). Muestra la hora, los códigos registrados y el nombre del volcado cuando está disponible. No carga modelos, lee conversaciones ni envía datos. Si la consola no tiene acceso al registro, consulta **Visor de eventos → Registros de Windows → Sistema**. Busca el evento 1001 de BugCheck con la hora del reinicio.

El evento 41 registra un apagado inesperado. El nombre de un controlador en la pantalla indica qué código se estaba ejecutando. Para investigar la causa conserva los volcados en `C:\Windows\Minidump` y consulta la [guía de Microsoft sobre reinicios inesperados](https://support.microsoft.com/es-es/windows/experience/performance-optimization/troubleshooting-windows-unexpected-restarts-and-stop-code-errors). Si hay indicios de errores de memoria, guarda el trabajo y ejecuta el [diagnóstico de memoria de Windows](https://support.microsoft.com/es-es/windows/experience/performance-optimization/how-to-fix-error-0xa-irql-not-less-or-equal) cuando puedas reiniciar.

| `modo_local` | Efecto al abrir una sesión nueva |
| --- | --- |
| `"pausa"` | Detiene las consultas al servidor local, el GGUF, su tokenizador y Guardian Angel. Desactiva F8 y el envío automático del dictado en el chat local. |
| `"cpu"` | Auto y GGUF usan `llama-completion` directamente. Desactiva la descarga de cálculos a la GPU, el servidor local y Guardian Angel. |
| `"hibrido"` | Auto busca CUDA y combina GPU y RAM. Si falta CUDA, usa CPU. GGUF elige solo CPU. El servidor y Guardian Angel permanecen desactivados. |
| `"normal"` | Usa los ajustes de cada motor. Es el valor predeterminado. |

**CPU sigue necesitando RAM para los pesos.** Espera a revisar el equipo antes de usar este modo después de un reinicio. Limita la ventana a 8192 tokens, la salida a 2048, las acciones a seis y la CPU a dos hilos. Respeta los límites inferiores que configures. Usa lotes de 256 y microlotes de 128. Necesitas una versión compatible de llama.cpp. Algunas distribuciones detectan CUDA al arrancar incluso sin asignarle cálculos. Si necesitas evitar la carga de esas bibliotecas, usa ejecutables de CPU para `binario` y `tokenizador`. Comprueba los límites con `neo contexto`.

Neo conserva el historial y la configuración de los servicios externos. Estos modos controlan las consultas del agente. El dictado con Whisper, los comandos que autorices y otros programas se ejecutan por separado. Para usar la nube, elige **F2 → NVIDIA** o `neo --modelo nvidia`. Revisa el texto antes de autorizar el envío. El cambio de motor por sí solo no envía el borrador.

### Qwen con GPU y RAM

El nombre de la cabecera y de **F2** corresponde a `modelo.nombre`. Neo muestra `qwen3.6` como **Qwen 3.6** y mantiene el identificador original al consultar una API. Para usar la tarjeta de tu equipo con llama.cpp, configura estas claves en la sección `[modelo]` de tu archivo actual.

```toml
motor = "auto"
modo_local = "hibrido"
```

La opción **GPU + RAM** llama al ejecutable local de llama.cpp. Si tienes una compilación con CUDA y otra solo para CPU, usa `binario_gpu` para la primera y `binario` para la segunda. Si omites `binario_gpu`, Neo utiliza `binario` para ambos casos. Conserva la ruta del GGUF en `pesos`. El tokenizador, si lo configuras, usa CPU.

Con **GPU auto** en la cabecera, `neo doctor --sin-mic` comprueba los dispositivos con `--list-devices` sin cargar los pesos. Al enviar un mensaje, Neo vuelve a comprobar CUDA y muestra el resultado en el chat. Si llama.cpp detecta una gráfica CUDA, ajusta las capas con un margen objetivo de 3072 MiB de VRAM. El reparto efectivo depende del modelo, de la memoria disponible y de llama.cpp. El modo híbrido usa lotes de 256 y microlotes de 128, hasta cuatro hilos, 16 384 tokens de contexto, 4096 de respuesta y ocho acciones. Respeta los límites inferiores de tu configuración.

Si falta CUDA al comenzar, se aplican los límites del modo CPU. Si falla una generación en curso, Neo se detiene. Para seleccionar solo CPU usa **F2 → Qwen 3.6 · CPU** o `neo --modelo gguf`. Cambiar de motor conserva el borrador sin enviarlo. **NVIDIA · nube** usa la pasarela remota y pide tu autorización por separado.

### Qwen con llama.cpp

Con `modo_local = "normal"`, `auto` intenta primero la API local. Si falla la conexión, intenta abrir el GGUF mediante `llama-completion`. Un error devuelto por el servidor se muestra para que puedas corregirlo. Los pesos y los programas de inferencia se instalan por separado. Si tienes los recursos del proyecto anterior puedes reutilizar sus rutas.

```toml
[modelo]
motor = "auto"
nombre = "qwen3.6"
url = "http://127.0.0.1:8080/v1"
binario = "~/.local/opt/llama.cpp/current/llama-completion"
pesos = "~/models/qwen3.6-35b-a3b-mtp/Qwen3.6-35B-A3B-UD-Q4_K_M.gguf"
pensar = false
contexto = 32768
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

### Contexto largo

Consulta `neo contexto` o `/contexto` para ver los límites configurados y los turnos guardados. Si usas Qwen con una ventana de 128K y tu equipo tiene memoria suficiente, puedes cambiar estas claves de la sección `[modelo]` existente. El indicador **128K** del chat también abre la vista de contexto.

```toml
contexto = 131072
max_tokens = 32768
limite_pasos = 32
espera_seg = 3600
tokenizador = "~/.local/opt/llama.cpp/current/llama-tokenize"
```

En este ejemplo, de los 131 072 tokens de la ventana quedan 97 280 para las instrucciones, la conversación y las herramientas. Neo reserva hasta 32 768 para responder, incluidos los de razonamiento, y 1024 para el formato. Puedes ver estas cantidades en `/contexto`.

Las solicitudes admiten hasta 512 KiB de texto y deben caber en la ventana. En local Neo conserva los turnos recientes completos que quepan. Si falta espacio, retira los más antiguos de esa consulta y luego abrevia resultados anteriores de herramientas. Conserva el historial en disco y mantiene completa tu petición actual.

Con GGUF, Neo pasa `contexto` a `llama-completion`. Para entradas largas usa el vocabulario de tus pesos si configuraste `tokenizador`. Sin esa opción, usa una estimación. Si trabajas con un servidor, configura la misma ventana en el proceso que carga los pesos, por ejemplo `--ctx-size 131072` en llama-server o llama-swap. La plantilla y los límites efectivos dependen del servidor.

Si quieres reducir la carga cuando Neo abre directamente el GGUF, puedes añadir estas dos opciones a `[modelo]`.

```toml
ahorrar_memoria = true
hilos_maximos = 6
```

El ahorro de memoria requiere una versión de `llama-completion` que admita `--no-repack`. Evita una copia adicional de los pesos en CPU. La velocidad depende del modelo y del procesador. El límite de hilos se aplica tanto al leer la petición como al generar la respuesta. Puedes ajustar cada opción por separado. Ambas conservan el contexto configurado y dejan intactos los servidores.

La pasarela de NVIDIA sigue recibiendo para revisión hasta seis turnos remotos recientes y tu mensaje actual. Antes de enviarlos, Neo te muestra el texto y solicita autorización. Las revisiones de Git siguen siendo independientes del historial.

### NVIDIA opcional

La pasarela debe escuchar en una dirección de bucle local. Los valores de partida son `http://127.0.0.1:4000/v1` y `nvidia/nemotron-3-ultra-550b-a55b` bajo `[nvidia]`, en las claves `url` y `nombre`. Neo busca la credencial de la pasarela en `NEO_NVIDIA_TOKEN` o `NEOCAT_NVIDIA_TOKEN`. Inyéctala con tu gestor de secretos. Evita ponerla en el repositorio, en los argumentos o en el archivo TOML.

En Linux y WSL2 con la pasarela habitual en `http://127.0.0.1:4000/v1`, si faltan las variables, Neo puede reconocer `~/.config/nvidia/agent.env`. Solo tras autorizar el turno lee la asignación literal `ANTHROPIC_AUTH_TOKEN`. Requiere que el archivo sea de tu usuario, privado y sin enlaces. El archivo no se ejecuta. Usa `usar_archivo_local = false` en `[nvidia]` para desactivar esta vía. Para una pasarela personalizada o en Windows nativo usa `NEO_NVIDIA_TOKEN`. Si ya tienes `nvidia-gateway` instalado, inicia la pasarela por separado con `nvidia-gateway iniciar`.

**F2** abre el selector. Cambiar de motor no envía un mensaje. Antes de compartir la petición, Neo te muestra su texto y los turnos recientes del mismo modo remoto. También pide permiso antes de enviar cada resultado de herramienta. Los recuerdos locales, las skills seleccionadas y el plan no se adjuntan automáticamente a NVIDIA. El audio siempre se transcribe en el equipo.

## Usar la voz

La captura requiere [FFmpeg](https://www.ffmpeg.org/ffmpeg-devices.html#pulse). En Linux usa PulseAudio o ALSA. En WSL2 comprueba la entrada de audio de WSLg y el permiso de micrófono de Windows. En Windows nativo usa `backend = "auto"` o `"dshow"`. Con `fuente = "default"` Neo busca la primera entrada de audio de [DirectShow](https://www.ffmpeg.org/ffmpeg-devices.html#dshow) al iniciar la captura. Para elegir otra, consulta `ffmpeg -list_devices true -f dshow -i dummy` y copia el nombre en `fuente`. La transcripción utiliza [whisper.cpp](https://github.com/ggml-org/whisper.cpp) en CPU mediante `whisper-rs`. Los [modelos de Whisper](https://github.com/ggml-org/whisper.cpp/tree/master/models) deben ser compatibles con esa biblioteca.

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
| Herramientas disponibles para el modelo y límites del turno | `/capacidades` y `/contexto` |
| Activar o desactivar los permisos de la sesión | **F8**, clic en **F8 Automático** o `/auto` |
| Enviar o añadir una línea | **Enter** o **Alt+Enter**. También **Ctrl+J** para una línea |
| Mover el cursor, borrar una palabra y limpiar | Flechas, **Ctrl+W** y **Ctrl+U** |
| Recuperar un mensaje anterior | **↑** al principio del borrador |
| Leer el historial o una propuesta larga | **RePág** y **AvPág**, o rueda del ratón |
| Alternar consulta y edición para el modelo | **Ctrl+R** |
| Cambiar el razonamiento local | **Ctrl+T** |
| Mostrar u ocultar al gato | **Ctrl+G** o **Ctrl+B** seguido de **G** |
| Ver a Neo de cerca | **F3** para acercar y **Esc** o **F3** para volver |
| Darle un mimo | **Ctrl+P**, `/mimos` o clic en Neo |
| Detener, cerrar una vista o rechazar | **Esc** |
| Salir con el editor vacío | **Ctrl+D** o `/salir` |

El editor reconoce caracteres compuestos, saltos de línea y pegado delimitado en terminales compatibles. Si la terminal intercepta un atajo, usa el comando equivalente o un control visible. Con el ratón activado, muchas terminales permiten seleccionar texto si mantienes **Shift**.

El historial vuelve al abrir la misma carpeta. `/nueva` archiva los turnos completados. `/sesiones` muestra sus identificadores y `/retomar ID` recupera una conversación. Las notas, preferencias y el objetivo activo pertenecen a la carpeta. `/recordar texto` conserva una decisión, `/memoria término` la busca y `/olvidar 2` quita la segunda nota de la memoria local.

Si se apaga el equipo durante una consulta local, abre de nuevo `neo` en la misma carpeta. Al obtener el bloqueo del proyecto, Neo limpia los archivos temporales de la consulta que usaban el modelo y el contador de tokens. Conserva los turnos completados y las ediciones guardadas. Revisa `/automatico` y `/cambios` antes de repetir la petición interrumpida. El permiso de sesión para ejecutar comandos caduca al cerrar el programa.

![Conversación con la versión compacta de Neo tras aprobar la edición](resultado.svg)

En Linux o WSL2, `neo tmux` abre o retoma una sesión por carpeta en el servidor aislado `tmux -L neo`. `neo tmux --modelo gguf --sin-animacion` aplica las dos preferencias al crear una sesión. Una sesión que ya estaba abierta conserva su estado. Puedes desprenderte con **Ctrl+B** y luego **D**. El modo directo funciona sin tmux. Una sola sesión a la vez administra las escrituras de cada carpeta. Desde otra terminal, en el mismo directorio, consulta o cancela la actividad.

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

`preguntar` pasa a consulta si rediriges la entrada, la salida o el diagnóstico. También puedes forzar ese modo con `--solo-lectura`. El modelo en consulta puede listar, leer y buscar texto. En modo local puede consultar la web y Engram si están habilitados. Cada operación que necesite una decisión se rechaza si falta una terminal interactiva. Un comando explícito como `/probar` es una petición separada que respeta el perfil de la carpeta. `revisar` realiza un turno independiente, sin conversaciones anteriores, notas, consultas web ni contexto de Engram.

Sin argumentos, `neo revisar` o `/revisar` prepara una revisión local de los cambios rastreados por Git dentro de la carpeta abierta. Incluye tanto el índice como las diferencias sin preparar. El filtro excluye nombres protegidos antes de solicitar el parche. Los archivos nuevos sin preparar quedan fuera. El límite depende del contexto y puede llegar a 192 KiB por parche y 160 rutas por grupo. Si el parche supera el límite, acota la revisión con una pregunta concreta. La petición guardada es un resumen de la acción. La respuesta del modelo puede citar fragmentos del parche.

Para un proyecto en Rust, `neo revisar --probar` o `/revisar --probar` propone ejecutar `cargo test --locked`. Si aceptas, Neo compara de nuevo el parche después de las pruebas y muestra la salida del comando separada del análisis del modelo local. Las salidas largas se recortan. Si Cargo falla, el comando de Neo también termina con error. La revisión por sí sola es estática y el modelo puede equivocarse.

## Datos y permisos

### Ediciones automáticas al inicio

Para arrancar con ediciones habituales activadas, añade `auto_ediciones = true` a la sección `[ui]` de tu archivo personal `neo.toml`. El valor predeterminado es `false`. El ajuste requiere seguimiento activo, un modelo local y un perfil que permita editar. Puedes comprobar las preferencias de inicio con `neo automatico` y el estado de la sesión abierta con `/automatico`.

Con **F8 Auto editar** o **F8 Edit ✓**, Neo muestra la propuesta, vuelve a comprobar el archivo y guarda cambios habituales de código y documentos. Pide permiso para comandos, configuraciones, instrucciones como `AGENTS.md`, deshacer y guardar notas en Engram. Las consultas web conservan la preferencia de `/internet`. El dictado queda en el editor hasta que pulses **Enter**. **F8** apaga este permiso en la sesión actual.

### Permisos automáticos con F8

En modo manual, pulsa **F8** o escribe `/auto` en el chat. Si ves **F8 Auto editar**, puedes esperar a la primera propuesta de comando y pulsar **F8** ahí. Para abrir el aviso antes de que llegue una propuesta, pulsa **F8** una vez para volver al modo manual y otra para ver el alcance del permiso.

Lee el aviso y confirma con **Ctrl+Y** o el botón **Activar**. Si Neo ya te está mostrando una propuesta, **Activar y aceptar** también la autoriza. **Esc** en ese aviso te devuelve a la propuesta original.

![Aviso que explica el alcance de F8 y permite aceptar la propuesta pendiente o volver](automatico.svg)

La barra muestra **F8 Auto activo** o **F8 Auto ✓** en una ventana estrecha. Neo deja una vista previa en la conversación y continúa. El permiso se limita a la sesión abierta y respeta estos ajustes.

- Con `/permisos archivos` puede crear, editar, deshacer y exportar el plan. Los comandos quedan bloqueados. Con `/permisos lectura` o en modo de lectura con **Ctrl+R**, F8 queda deshabilitado.
- Con `/permisos confirmar` también puede ejecutar programas, pruebas, Guardian Angel, el diagnóstico de Gentle AI y las herramientas MCP configuradas. **Estos programas pueden leer o borrar archivos fuera de la carpeta y acceder a la red con tu cuenta.** Usa F8 solo en proyectos de confianza.
- Si la web está habilitada, los sitios permitidos pueden recibir consultas del modelo sin otra pregunta, incluso con la preferencia `pregunta`. Si Engram está habilitado, Neo puede guardar notas y copiar el plan. F8 conserva la lista de sitios y respeta la web apagada.
- El envío a NVIDIA y los ajustes que amplían el acceso siempre requieren una decisión manual. El dictado espera a que revises el texto y lo envíes, incluso si configuraste `/voz mandar`.

Pulsa **F8** otra vez para que Neo pregunte antes de la siguiente acción. Un programa que ya está en marcha sigue ejecutándose. Para interrumpir el turno, usa **Esc** o `neo parar`. Las ediciones ya guardadas se conservan. El permiso se apaga al interrumpir el turno, cambiar de modelo o de perfil, modificar la configuración de web o seguimiento, pasar a lectura, abrir otra conversación o salir de Neo.

`/auto` controla los permisos en la interfaz. `/automatico` configura el seguimiento, Engram y la web por carpeta. Los comandos desde otra terminal y los scripts siguen sus propias reglas de confirmación.

### Lo que puede cambiar Neo

`neo permisos` y `/permisos` muestran el sistema, la carpeta, el acceso observado y el perfil guardado. En Windows Neo solicita a la carpeta el [derecho de listar y crear archivos](https://learn.microsoft.com/en-us/windows/win32/fileio/file-access-rights-constants) sin escribir una prueba. Cada archivo puede tener permisos distintos. En WSL2 también cuentan los permisos de la unidad de Windows.

| Perfil por proyecto | Acciones que puede proponer el agente |
| --- | --- |
| `neo permisos lectura` | Consultar archivos. El historial y las lecturas web y de memoria configuradas siguen disponibles. |
| `neo permisos archivos` | También crear, editar, deshacer y exportar el plan con tu permiso. |
| `neo permisos confirmar` | También ejecutar comandos, revisar con GGA y usar MCP con autorización. Es el perfil inicial. |

En el chat, subir de perfil, autorizar un dominio o activar consultas automáticas requiere **Ctrl+Y**. Desde tu terminal, el comando que escribes elige la preferencia. El perfil se recuerda al volver a abrir esa carpeta. Neo trabaja con tu cuenta actual. No cambia permisos del sistema, políticas de PowerShell, cuentas ni reglas del firewall.

Las herramientas de archivos operan dentro de la carpeta abierta, con rutas relativas. Leen texto UTF-8 de hasta 256 KiB. Se omiten enlaces, archivos con varios enlaces físicos, carpetas de compilación, archivos ocultos salvo excepciones explícitas y nombres comunes de credenciales. Los filtros de [workspace.rs](../src/workspace.rs) no detectan todos los secretos posibles. Abre una carpeta de proyecto concreta.

Para editar, el fragmento original debe ser único. Neo presenta la diferencia y vuelve a comparar el archivo antes de guardarlo, también con F8 activo. En modo manual, **Ctrl+Y** acepta una sola propuesta y **N** o **Esc** la rechazan. La voz, el texto pegado y **Enter** no conceden permisos. La lista de deshacer conserva hasta 20 ediciones nativas con sus textos completos. Un cambio de un programa externo requiere sus propias herramientas de recuperación.

`/probar` propone `cargo test --locked`. También puedes pedir `neo ejecutar -- git status` o, desde WSL con interoperabilidad, `neo ejecutar -- powershell.exe -NoProfile -NonInteractive -Command Get-Location`. Lee el nombre del programa resuelto y los parámetros. **Los comandos y los servidores MCP se ejecutan con tus permisos de usuario.** Pueden acceder a la red, leer archivos externos y lanzar subprocesos. Neo limita el entorno heredado y el tiempo de ejecución. Estos límites no aíslan un programa del sistema operativo.

### Buscar sin pedir permiso

Ejecuta `neo internet directo` en la carpeta del proyecto o usa `/internet directo` en el chat. Desde el chat, confirma el cambio de preferencia una vez. Neo recordará la elección. Para usarla como valor general, establece `modo = "directo"` en la sección `[web]` de `neo.toml`. Las preferencias específicas de cada carpeta tienen prioridad.

Prueba «Busca en internet Rust», «Busca Tokio en internet» o `/web github: engram`. Con Qwen en pausa o NVIDIA seleccionado, la búsqueda explícita muestra el contenido de la fuente sin iniciar un turno de modelo, leer Engram ni enviar nada a NVIDIA. Con el modelo local disponible, Neo puede resumir las fuentes y reformular la búsqueda. Usa `/web` para ver directamente los resultados con cualquier motor.

**Los sitios permitidos pueden recibir términos y direcciones que añada el modelo sin que los revises.** Evita información privada. Se mantienen los filtros de credenciales, rutas y dominios. El modo directo no activa F8 ni autoriza programas, ediciones o envíos a NVIDIA. Escribe `/internet` para revisar la lista o `/internet pregunta` para recuperar las confirmaciones en modo manual.

### Qué puede salir del equipo

- La inferencia local usa un ejecutable o la API de bucle local que configures. Comprueba a dónde reenvía las solicitudes ese servicio.
- NVIDIA usa una pasarela local que las reenvía a la nube. Elegir este motor requiere una decisión expresa antes de compartir datos.
- `/web https://doc.rust-lang.org/book/` solicita una página. `/web libro de Rust` consulta DuckDuckGo Lite. `/web github: engram` busca repositorios públicos mediante la [API de GitHub](https://docs.github.com/en/rest/search/search#search-repositories). El sitio ve tu IP, la ruta y los parámetros. Evita datos personales y código privado en las búsquedas.
- Si [GitHub limita las consultas](https://docs.github.com/en/rest/using-the-rest-api/best-practices-for-using-the-rest-api#handle-rate-limit-errors-appropriately) y comunica una espera de hasta 65 segundos, Neo puede repetir la misma lectura automática una vez por turno. Pulsa **Esc** para cancelar. Una solicitud que necesitó tu confirmación termina al recibir el límite. Para leer estos plazos se necesita curl 7.84 o posterior.
- Con `/internet automatico` las frases de una línea «Busca en internet …», «Busca en GitHub …» y «Resume https://…» consultan la fuente antes de que responda el modelo local. Si el modelo agrega datos, Neo muestra la dirección y pide permiso salvo que hayas activado F8. Las verificaciones de privacidad cubren patrones habituales de credenciales y rutas. Revisa lo que compartes.
- `/internet pregunta` pide permiso por cada solicitud en modo manual. `/internet apagado` retira esa herramienta del modelo. `/internet permitir ejemplo.org` y `/internet bloquear ejemplo.org` ajustan la lista de esta carpeta. No incluyen subdominios ni activan por sí solos la web. Consulta la lista efectiva con `neo internet`.
- El agente puede consultar la web en edición y consulta locales. La revisión y los turnos de NVIDIA carecen de esta herramienta. La preferencia web no controla la pasarela de NVIDIA, los programas autorizados, los servidores MCP, las descargas de instalación ni las conexiones de las integraciones externas.
- El lector usa [curl](https://curl.se/docs/manpage.html) sobre HTTPS, comprueba el dominio exacto, admite texto de hasta 1 MiB y sigue hasta tres redirecciones HTTPS dentro del mismo dominio. No ejecuta JavaScript. Si DuckDuckGo solicita verificación, usa una URL pública o busca en GitHub. Neo evita reenviar tu consulta a un segundo proveedor por su cuenta.

Para cambiar la lista inicial de todas las carpetas, ajusta `web.dominios` en el TOML. Esta lista corta incluye los dos buscadores y el manual de Rust.

```toml
[web]
modo = "pregunta"
dominios = ["doc.rust-lang.org", "docs.rs", "lite.duckduckgo.com", "api.github.com"]
```

### Archivos locales

| Ubicación habitual | Contenido |
| --- | --- |
| `~/.config/neo/neo.toml` | Preferencias generales y programas opcionales |
| `~/.local/state/neo/proyectos/<clave>/diario.json` | Conversaciones, notas, objetivos, preferencias de carpeta y ediciones recientes |
| `~/.local/state/neo/proyectos/<clave>/raiz` | Ruta canónica que identifica la carpeta |
| `~/.local/state/neo/herramientas` | Instalaciones opcionales con versión propia |

En Linux y WSL2 Neo usa `XDG_CONFIG_HOME` y `XDG_STATE_HOME` si son rutas absolutas. Los directorios y archivos nuevos de datos se crean con permisos privados. En Windows usa `%LOCALAPPDATA%\NeoCat\neo.toml` y `%LOCALAPPDATA%\NeoCat\datos\` con permisos heredados de la carpeta de tu cuenta. `NEO_HOME` con una ruta absoluta reúne `neo.toml` y `datos/` bajo esa ruta en ambos sistemas. Cambiar la ubicación física del proyecto cambia su clave. El diario se almacena en texto legible. La memoria externa tiene su propio almacenamiento. Excluye esas carpetas de cualquier sincronización pública.

### Movimiento y color

```toml
[ui]
reduced_motion = true
sin_raton = false
campana = false
```

`/movimiento` cambia la animación durante la sesión. `neo --sin-animacion` arranca con poses quietas. `NO_COLOR=1 neo` utiliza un gato de texto y conserva las etiquetas de estado. Puedes desactivar la captura de ratón si prefieres la selección nativa.
