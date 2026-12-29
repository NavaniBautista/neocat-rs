<p align="center">
  <a href="#probar-a-neo"><img src="docs/portada.svg" alt="NeoCat. Código y voz en tu terminal. Neo es un gato atigrado de ojos dorados." width="100%"></a>
</p>

<p align="center">
  <a href="#probar-a-neo"><strong>Empezar</strong></a> &nbsp;·&nbsp;
  <a href="docs/manual.md">Manual</a> &nbsp;·&nbsp;
  <a href="docs/gentleman.md">Gentleman</a> &nbsp;·&nbsp;
  <a href="docs/pruebas.md">Pruebas</a> &nbsp;·&nbsp;
  <a href="src/ui/cat.rs">Dibujo de Neo</a>
</p>

**Neo es tu gato programador.** Abre una carpeta, dile qué quieres cambiar y mira cómo sigue la tarea. Cuando aparece un signo de interrogación junto a su oreja, revisa la propuesta. Puedes autorizar un cambio con **Ctrl+Y** o pulsar **F8 Automático** para que continúe sin interrumpirte en cada paso.

NeoCat funciona en **Linux, WSL2 y Windows**. El agente, el editor y el dibujo están escritos en Rust. El modelo predeterminado es Qwen3.6 local y el dictado en español se procesa en tu equipo. Puedes activar el seguimiento de tareas, la memoria de Engram y las consultas web por proyecto.

## Probar a Neo

Si Windows se reinició al enviar un mensaje, [pausa el modelo local y revisa los eventos de Windows](docs/manual.md#si-windows-se-reinicia-al-enviar-un-mensaje) antes de intentarlo de nuevo.

Para usar Neo sin compilar, abre la última [ejecución de pruebas de esta rama](https://github.com/NavaniBautista/neocat-rs/actions/workflows/pruebas.yml?query=branch%3Afeat%2Fneo-automatico), descarga `neo-Windows-X64` o `neo-Linux-X64` y extrae el ZIP completo. Incluye las herramientas verificadas y una [guía de inicio](docs/LEEME.txt). En Windows abre `Configurar-Neo.cmd` y en Linux usa `chmod +x ./neo`. Prueba la interfaz con `.\neo.exe demo` o `./neo demo`.

Si tienes Rust estable y el compilador de tu sistema, también puedes probar la interfaz desde la raíz del repositorio.

```sh
cargo run --locked --no-default-features -- demo
```

Escribe «Cambia el saludo» y pulsa **Enter**. Neo ensaya una edición ficticia. Prueba **N** para rechazar o **Ctrl+Y** para aceptar. El ensayo funciona sin micrófono, pesos ni servidor. Con el editor vacío, **Ctrl+D** cierra la aplicación.

Para compilar la versión con voz, sigue la [preparación de tu sistema](docs/manual.md#primera-ejecución). Si usas Linux sin libclang, ejecuta primero `export WHISPER_DONT_GENERATE_BINDINGS=1`.

```sh
cargo install --locked --path .
neo --version
```

## Un permiso para toda la sesión

Con `neo` abres tu chat real. Escribe `/capacidades` para ver qué puede hacer el modelo en esa carpeta y `/contexto` para consultar los límites de entrada, respuesta y acciones. En la terminal también puedes usar `neo capacidades`, `neo contexto` y `neo automatico`.

Si elegiste [ediciones automáticas al inicio](docs/manual.md#ediciones-automáticas-al-inicio), **F8 Auto editar** indica que Neo puede guardar cambios habituales de código y documentación. Los comandos requieren tu permiso. **F8** vuelve al modo manual.

En un proyecto de confianza, pulsa **F8 Automático** o escribe `/auto`. Revisa el alcance y haz clic en **Activar** o pulsa **Ctrl+Y**. Si ya estás viendo una propuesta, **Activar y aceptar** la incluye. Prueba el botón con `neo demo` sin tocar archivos.

Con **F8 Auto activo**, Neo muestra los cambios y ejecuta las acciones que permite la carpeta. **F8** vuelve al modo manual sin detener el turno. **Esc** detiene la tarea y apaga el permiso. El permiso para ejecutar comandos caduca al salir.

**Los comandos pueden modificar archivos fuera del proyecto y usar internet con tu cuenta.** Si solo quieres automatizar ediciones, elige `/permisos archivos` antes de activar F8. Consulta el [alcance de F8](docs/manual.md#permisos-automáticos-con-f8) para la web, Engram y las herramientas externas.

## Activar la memoria y las consultas web

Entra a tu carpeta de trabajo. El primer comando te muestra lo que Neo instalaría. El segundo verifica las descargas de [Gentleman](docs/gentleman.md) y crea la configuración si hace falta. En Windows nativo instala Engram. En Linux y WSL2 incluye Gentle AI y Guardian Angel.

```sh
neo instalar --automatico
neo instalar --automatico --aplicar
neo automatico activar
neo permisos
neo doctor --sin-mic
neo
```

La instalación conserva cualquier `neo.toml` anterior. `neo automatico activar` elige el modo para esta carpeta. Si falta un modelo, [conecta tu servidor o configura los pesos de Qwen](docs/manual.md#preparar-el-modelo). El lector web funciona por separado con `neo web https://doc.rust-lang.org/book/`.

**F2** muestra el nombre del modelo configurado, incluso en pausa. En [modo híbrido](docs/manual.md#qwen-con-gpu-y-ram), elige **Qwen 3.6 · GPU + RAM** para usar CUDA cuando esté disponible o **Qwen 3.6 · CPU** para prescindir de la gráfica. **NVIDIA · nube** abre una sesión remota con permisos propios.

Dentro de Neo prueba «Busca en GitHub engram», «Busca en internet novedades de Rust» o «Resume https://doc.rust-lang.org/book/». Neo incluye las fuentes que pudo leer. Si un sitio falta en la lista, usa `/internet permitir ejemplo.org`. Para revisar las acciones de esta carpeta, escribe `/automatico`.

Para buscar **sin confirmar cada lectura**, ejecuta `neo internet directo` en la carpeta del proyecto. Los sitios permitidos pueden recibir términos añadidos por el modelo. Con el modelo local en pausa o NVIDIA seleccionado, «Busca en internet …» muestra los resultados directamente, sin iniciar el modelo ni compartirlos con NVIDIA. Usa `/internet pregunta` para volver a las confirmaciones.

**Desde Windows** puedes abrir una carpeta con `.\neo.exe -C 'C:\Proyectos\app'`. Si tu modelo ya vive en WSL, [usa tu mismo Neo de Linux desde PowerShell](docs/manual.md#windows-y-wsl2). Así conservas la memoria y el modelo que usas en Linux.

![Pantalla de bienvenida con el gato, el modelo local, el editor y los atajos](docs/inicio.svg)

## Un cambio de principio a fin

1. Pulsa **F9**, di «En saludo.txt cambia Sol por Luna» y vuelve a pulsar **F9**. Revisa el texto y pulsa **Enter**.
2. Neo lee el archivo y propone el cambio. En modo manual, **Ctrl+Y** autoriza esa propuesta una sola vez. El dictado nunca acepta permisos.
3. Usa **F4** para ver las diferencias de Git. Con `/deshacer` puedes revisar y revertir la última edición de Neo si el archivo sigue intacto.

![Neo enseña el cambio de Sol por Luna y espera tu decisión](docs/permiso.svg)

| Quiero… | Uso |
| --- | --- |
| Activar o quitar los permisos automáticos de esta sesión | **F8** o `/auto` |
| Consultar sin darle herramientas de escritura al modelo | **Ctrl+R** o `/consulta` seguido de la pregunta |
| Elegir el modelo o cambiar el razonamiento local | **F2** o **Ctrl+T** |
| Ver las herramientas, el contexto y la configuración automática | `/capacidades`, `/contexto`, `/automatico` |
| Dictar, cancelar o retirar un dictado intacto | **F9** o **Shift+F9** |
| Conservar una decisión en esta carpeta | `/recordar Usamos fechas ISO` |
| Volver al trabajo de ayer | `/plan`, `/sesiones` y `/retomar ID` |
| Consultar la actividad y activar el seguimiento sin web ni Engram | `/automatico` y `/automatico local` |
| Elegir el acceso por carpeta | `/permisos lectura`, `/permisos archivos` o `/permisos confirmar` |
| Revisar los cambios de Git o hacer una pregunta independiente | `/revisar` o `/revisar Busca regresiones en src/voice.rs` |
| Revisar un cambio de Rust junto con el resultado de las pruebas | `/revisar --probar` |
| Controlar las lecturas web | `/internet directo`, `/internet automatico`, `/internet pregunta` o `/internet apagado` |
| Detener el turno | **Esc** o `neo parar` desde otra terminal |
| Ver a Neo de cerca y volver al chat | **F3** para acercar y **Esc** para volver |
| Acariciar a Neo | Clic en el gato o **Ctrl+P** |
| Abrir la guía | **F1** o `/ayuda` |

## El ecosistema de Gentleman

Neo incorpora planes recuperables, tareas con evidencias, memoria local y lectura de `SKILL.md`. Prueba `/skill revisar-neo` dentro de este repositorio y después pide a Neo que revise un cambio. Puedes conectar **Engram**, **Guardian Angel**, el diagnóstico de **Gentle AI** y servidores **MCP** de tu elección. La [guía de Gentleman](docs/gentleman.md) incluye un ejemplo de ODD completo y los límites de cada integración.

```sh
neo gentleman
neo instalar --gentleman
neo instalar --gentleman --aplicar
```

El último comando solo instala las herramientas. Si ya usaste `neo instalar --automatico --aplicar`, puedes omitirlo. Para dejar de usar la web, Engram y el seguimiento en esta carpeta, escribe `/automatico apagar`. El modelo local nunca cambia a NVIDIA por su cuenta.

## El gato cuenta lo que pasa

![Neo saluda, escucha, transcribe y piensa](docs/poses.svg)
![Neo lee, escribe, comprueba el resultado y pide permiso](docs/trabajo.svg)
![Neo celebra, señala un fallo, recibe mimos y duerme](docs/descanso.svg)

Prueba `neo demo` y pulsa **F3**. Neo parpadea, mueve las orejas y cierra los ojos si lo acaricias con **Ctrl+P**. En [WSL2 con Windows Terminal](docs/manual.md#windows-y-wsl2) el retrato aprovecha los píxeles disponibles. Si la ventana es alta y estrecha, Neo aparece arriba de la conversación.

La [galería](examples/galeria.rs) usa las mismas poses que la terminal. Para verlas quietas, ejecuta `neo --sin-animacion`.

**Privacidad.** Los turnos, las notas y las copias de las últimas ediciones viven en el equipo, en texto legible. Revisa los permisos antes de ejecutar algo. Los programas y servidores MCP autorizados pueden acceder a tus archivos y a la red con tu cuenta. Lee [qué datos salen del equipo](docs/manual.md#datos-y-permisos).

[Plan inicial](PLAN.md) · [Proyecto de referencia](https://github.com/NavaniBautista/neocat) · [Arquitectura y pruebas](docs/pruebas.md)
