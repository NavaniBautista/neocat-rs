# Cómo verificar NeoCat

[Inicio](../README.md) · [Manual](manual.md) · [Gentleman](gentleman.md)

## Recorrido del código

| Archivo | Responsabilidad |
| --- | --- |
| [main.rs](../src/main.rs) y [cli.rs](../src/cli.rs) | Comandos, diagnóstico, permisos de consola y eventos |
| [agent.rs](../src/agent.rs) | Turnos, herramientas, revisión y canales de autorización de un solo uso |
| [model.rs](../src/model.rs) | Chat Completions, eventos SSE, llamadas a herramientas, Qwen en GGUF y pasarela opcional |
| [workspace.rs](../src/workspace.rs) | Lectura por descriptores, propuestas, validación antes de guardar y deshacer |
| [store.rs](../src/store.rs) | Bloqueo de sesión, estado, notas, objetivos e historial de cada carpeta |
| [odd.rs](../src/odd.rs) | Relación entre tareas y evidencias, documento de trabajo y archivo |
| [gentle.rs](../src/gentle.rs) e [install.rs](../src/install.rs) | Skills, Engram, GGA, Gentle AI, MCP y herramientas verificadas |
| [voice.rs](../src/voice.rs) | FFmpeg, Whisper, detector de voz y condiciones para enviar un dictado |
| [ui](../src/ui) | Editor, vistas, teclado, ratón, animación y representación de celdas |
| [process.rs](../src/process.rs) y [web.rs](../src/web.rs) | Procesos acotados y lecturas HTTPS con lista de dominios |

Una petición genera un trabajo. El motor comunica estados, texto, propuestas y resultados mediante eventos. La consola y la interfaz usan el mismo motor. Cuando hace falta permiso, una propuesta incluye su propio canal de respuesta. Un rechazo finaliza esa propuesta y el texto dictado queda fuera de ese canal.

La terminal dibuja dos píxeles verticales por celda. Las formas de 41 × 36 y 21 × 18 tienen dibujos independientes. Una tercera representación usa seis columnas de texto. El programa conserva la vista anterior y solo escribe las filas que cambiaron. El editor mueve el cursor por grupos de caracteres, incluidos acentos y emojis compuestos.

## Pruebas habituales

Desde la raíz del proyecto, con Git y la cadena de compilación instalados, ejecuta estos comandos. Las pruebas habituales usan directorios temporales y procesos de prueba. No requieren descargar pesos, activar el micrófono o configurar una cuenta de proveedor.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked --all-targets
cargo test --locked --no-default-features --all-targets
cargo build --locked --release
```

- [Archivos](../tests/archivos.rs) comprueba rutas protegidas, enlaces, escrituras concurrentes y restauración.
- [Agente](../tests/agente.rs) cubre rechazo y aprobación, resultados fallidos, cambios del índice, Engram, MCP, consultas web, ODD y la revisión con Cargo.
- [Consola](../tests/cli.rs) comprueba preferencias por carpeta, configuración no destructiva, paquetes alterados, silencio y recuperación entre procesos.
- [Terminal](../tests/terminal.rs) inicia el binario real en una pseudoterminal Linux. Simula teclas, ratón, pegado delimitado y cambios de tamaño. Comprueba que un permiso no se acepte con texto pegado ni con Enter.
- [Vistas](../tests/vistas.rs) verifica tamaños desde ventanas mínimas hasta 220 × 60, posición del cursor, permisos, modo monocromo y movimiento reducido.

## Pruebas optativas con recursos locales

Se omiten cuatro pruebas en el recorrido normal. Los modelos deben estar en las rutas predeterminadas de [config.rs](../src/config.rs). El archivo de voz usado es el [ejemplo es-mx.wav de Azure-Samples](https://github.com/Azure-Samples/cognitive-services-speech-sdk/blob/master/samples/java/jre/console/es-mx.wav). La prueba de GGA necesita la copia de su versión fijada descrita en [instalación sin conexión](gentleman.md#instalar-solo-lo-que-necesites). Ninguno de estos materiales forma parte del repositorio.

```sh
export NEO_PRUEBA_WAV=/ruta/absoluta/es-mx.wav
export NEO_PAQUETES=/ruta/absoluta/paquetes
cargo test --locked --release --all-targets -- --include-ignored --test-threads=1
```

| Caso | Qué se comprueba |
| --- | --- |
| `reconoce_espanol_de_mexico` | La transcripción de las dos preguntas de la muestra coincide después de normalizar puntuación y mayúsculas. |
| `dictado_desde_f9_y_retirada_desde_shift_f9` | En una pseudoterminal se inyecta PCM en lugar del dispositivo físico. Whisper devuelve un borrador editable y Shift+F9 lo retira sin crear un turno. |
| `qwen_propone_edita_y_deshace_en_la_terminal_real` | El GGUF de Qwen3.6 propone un cambio concreto. La prueba revisa la diferencia antes de autorizar y comprueba el contenido final y el restaurado. Una respuesta distinta del modelo puede hacer que la prueba falle. |
| `instala_una_copia_local_y_la_conserva` | SHA-256 de GGA, segunda instalación sin sobrescritura y precedencia de la ruta configurada. |

Para repetir solo la prueba del agente local, usa `cargo test --locked --release --test terminal qwen_propone -- --ignored`. La prueba trabaja con un archivo ficticio en una carpeta temporal. El modelo recibe una instrucción para leer y editar ese archivo. El controlador espera ver su nombre y los dos renglones de la propuesta antes de enviar la tecla de confirmación.

## Qué se verificó en la primera entrega

Se utilizó Linux x86-64 bajo WSL2, Rust 1.99.1, ejecución sin conexión y dependencias presentes en la caché de Cargo. Se probaron el GGUF Qwen3.6 35B-A3B, Whisper large v3 turbo y Silero. También se recorrieron estos casos fuera de la batería automatizada.

- **Revisión de código.** Una función de resta sumaba por error. En la primera lectura, el modelo local localizó el defecto y también se equivocó al predecir el resultado de la prueba. Con `neo revisar --probar`, Cargo informó que el valor era 9 y se esperaba 5. Neo conservó la salida fallida y el modelo explicó la causa. Al corregir la función, Cargo pasó y la revisión terminó sin hallazgos. El resultado de un programa sigue siendo la referencia para verificar su ejecución.
- **Guardian Angel.** El [código de GGA 2.10.1](https://github.com/Gentleman-Programming/gentleman-guardian-angel/tree/1124c3672f082c56b033c4e23a30e95d0e8cd593) procesó lo preparado en Git. El archivo de trabajo tenía una línea adicional que se comprobó que quedó fuera de la revisión. Un adaptador temporal entregó la petición de GGA a Qwen en GGUF y devolvió la respuesta al proveedor. El transporte HTTP real quedó sin verificar.
- **Permisos.** La prueba de NVIDIA usó una credencial ficticia y rechazó el envío. Los contratos de Engram, Gentle AI, MCP y la herramienta web se probaron con procesos o respuestas controlados.

El entorno restringido impidió crear el socket de tmux y acceder a servicios de red desde la terminal. Faltó probar la API local por HTTP, la pasarela de NVIDIA en línea, sitios en vivo y servidores MCP de terceros. También quedó pendiente la entrada de un micrófono físico, la aceleración por GPU y la ejecución de las distribuciones de Engram y Gentle AI.

## Reproducir las vistas

```sh
cargo run --locked --example galeria
cargo run --locked --example galeria -- --docs
git diff -- docs
```

La primera orden genera ejemplos de distintos tamaños en `target/`. La segunda actualiza las ilustraciones de esta guía. Las capturas se componen desde el mismo búfer de celdas del programa y contienen datos de ejemplo. La portada anima fotogramas de la pose de escritura solo cuando el visor permite movimiento.

## Mantenimiento del bloqueo

Usa `--locked` para reproducir la compilación. La caché utilizada en esta entrega contiene Serde 1.0.229. El índice de Cargo ya marcaba esa versión como retirada de resoluciones nuevas. El archivo de bloqueo conserva los paquetes que sí se pudieron compilar y probar aquí. Al actualizar con acceso al registro, revisa [las versiones de Serde](https://github.com/serde-rs/serde/releases) y repite las pruebas después de `cargo update -p serde --precise 1.0.230`.
