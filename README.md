<p align="center">
  <a href="#probar-a-neo"><img src="docs/portada.svg" alt="NeoCat. Código y voz en tu terminal. Neo teclea frente a su computadora." width="100%"></a>
</p>

<p align="center">
  <a href="#probar-a-neo"><strong>Empezar</strong></a> &nbsp;·&nbsp;
  <a href="docs/manual.md">Manual</a> &nbsp;·&nbsp;
  <a href="docs/gentleman.md">Gentleman</a> &nbsp;·&nbsp;
  <a href="docs/pruebas.md">Pruebas</a> &nbsp;·&nbsp;
  <a href="src/ui/cat.rs">Dibujo de Neo</a>
</p>

**Neo es tu gato programador.** Abre una carpeta, dile qué quieres cambiar y mira cómo sigue la tarea. Cuando necesita tu decisión, levanta la pata y te enseña la propuesta. Puedes aceptarla una vez, rechazarla o detener el turno.

El agente, el editor, los permisos, el historial y el dibujo están escritos desde cero en Rust. NeoCat tiene repositorio e historial propios. Funciona sin OpenCode. El modelo predeterminado es Qwen3.6 local y el dictado en español se procesa en el equipo.

## Probar a Neo

Desde la raíz del repositorio en Linux o WSL2, usa Rust estable, Cargo, CMake y un compilador de C y C++. Para probar solo la interfaz basta con Rust y las herramientas de compilación del sistema.

```sh
cargo run --locked --no-default-features -- demo
```

Escribe «Cambia el saludo» y pulsa **Enter**. Neo ensaya una edición ficticia. Prueba **N** para rechazar o **Ctrl+Y** para aceptar. El ensayo funciona sin micrófono, pesos ni servidor. Con el editor vacío, **Ctrl+D** cierra la aplicación.

Para instalar la versión con voz y abrir tu carpeta de trabajo, ejecuta lo siguiente desde el repositorio.

```sh
cargo install --locked --path .
neo doctor --sin-mic
neo -C ~/mi-proyecto
```

Si ya estás en el proyecto, basta con `neo`. El [manual de instalación](docs/manual.md#preparar-el-modelo) explica cómo elegir los pesos, conectar llama.cpp y configurar el micrófono. `neo instalar` muestra la configuración prevista. Añade `--aplicar` para crearla.

![Pantalla de bienvenida con el gato, el modelo local, el editor y los atajos](docs/inicio.svg)

## Un cambio de principio a fin

1. Pulsa **F9**, di «En saludo.txt cambia Sol por Luna» y vuelve a pulsar **F9**. Revisa el texto y pulsa **Enter**.
2. Neo lee el archivo y propone el cambio. **Ctrl+Y** autoriza esa propuesta una sola vez. El dictado nunca acepta permisos.
3. Usa **F4** para ver las diferencias de Git. Con `/deshacer` puedes revisar y revertir la última edición de Neo si el archivo sigue intacto.

![Neo enseña el cambio de Sol por Luna y espera tu decisión](docs/permiso.svg)

| Quiero… | Uso |
| --- | --- |
| Consultar sin darle herramientas de escritura al modelo | **Ctrl+R** o `/consulta` seguido de la pregunta |
| Elegir el modelo o cambiar el razonamiento local | **F2** o **Ctrl+T** |
| Dictar, cancelar o retirar un dictado intacto | **F9** o **Shift+F9** |
| Conservar una decisión en esta carpeta | `/recordar Usamos fechas ISO` |
| Volver al trabajo de ayer | `/plan`, `/sesiones` y `/retomar ID` |
| Revisar los cambios de Git o hacer una pregunta independiente | `/revisar` o `/revisar Busca regresiones en src/voice.rs` |
| Revisar un cambio de Rust junto con el resultado de las pruebas | `/revisar --probar` |
| Controlar las lecturas web | `/internet pregunta`, `/internet apagado` o `/internet automatico` |
| Detener el turno | **Esc** o `neo parar` desde otra terminal |
| Acariciar a Neo | Clic en el gato o **Ctrl+P** |
| Abrir la guía | **F1** o `/ayuda` |

## El ecosistema de Gentleman

Neo incorpora planes recuperables, tareas con evidencias, memoria local y lectura de `SKILL.md`. Prueba `/skill revisar-neo` dentro de este repositorio y después pide a Neo que revise un cambio. Puedes conectar **Engram**, **Guardian Angel**, el diagnóstico de **Gentle AI** y servidores **MCP** de tu elección. La [guía de Gentleman](docs/gentleman.md) incluye un ejemplo de ODD completo y los límites de cada integración.

```sh
neo gentleman
neo instalar --gentleman
neo instalar --gentleman --aplicar
```

El último comando descarga y verifica las herramientas opcionales para Neo. Engram se activa por separado. El modo local no cambia automáticamente a NVIDIA.

## El gato cuenta lo que pasa

![Neo saluda, escucha, transcribe y piensa](docs/poses.svg)
![Neo lee, escribe, comprueba el resultado y pide permiso](docs/trabajo.svg)
![Neo celebra, señala un fallo, recibe mimos y duerme](docs/descanso.svg)

La [galería](examples/galeria.rs) sale del mismo código que dibuja la terminal. Usa `neo --sin-animacion` para ver las poses quietas. Una terminal de 80 × 24 muestra el dibujo compacto. A partir de 94 columnas y con suficiente alto, Neo cabe de cuerpo entero al lado de la conversación.

**Privacidad.** Los turnos, las notas y las copias de las últimas ediciones viven en el equipo, en texto legible. Revisa los permisos antes de ejecutar algo. Los programas y servidores MCP autorizados pueden acceder a tus archivos y a la red con tu cuenta. Lee [qué datos salen del equipo](docs/manual.md#datos-y-permisos).

[Plan inicial](PLAN.md) · [Proyecto de referencia](https://github.com/NavaniBautista/neocat) · [Arquitectura y pruebas](docs/pruebas.md)
