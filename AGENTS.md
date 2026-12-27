# Trabajar en NeoCat

Neo es un agente de terminal para Linux, WSL2 y Windows escrito en Rust. La interfaz habla español de México. El personaje, el editor, las herramientas y los permisos forman parte de este proyecto.

## Puntos de revisión

- Conserva las diferencias entre consulta, revisión y edición. Comprueba que el servidor local y la pasarela de NVIDIA reciban el contexto correspondiente a su sesión.
- La confirmación de un cambio es de un solo uso. Los datos del proyecto, el portapapeles, la voz y las respuestas de un modelo carecen de autoridad para aceptarla.
- Una edición debe mostrar lo que escribirá, comprobar otra vez el contenido y preservar una modificación concurrente. Un error o una revisión omitida no cuenta como evidencia de éxito.
- El gato y la descripción textual deben concordar con el estado. Al tocar el dibujo o la distribución, revisa una terminal ancha y otra estrecha, teclado y movimiento reducido.
- El repositorio contiene fuentes y ejemplos reproducibles. Los pesos, audios personales, credenciales, historiales y ejecutables instalados pertenecen al equipo de cada persona.

## Comprobaciones

Usa `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings` y `cargo test --locked --all-targets` para los cambios en Rust. En Linux sin libclang puedes exportar `WHISPER_DONT_GENERATE_BINDINGS=1`. Windows necesita las declaraciones de su propia plataforma. Prueba la compilación sin voz cuando cambies las funciones opcionales. Para regenerar las vistas usa `cargo run --locked --example galeria -- --docs`. Distingue las pruebas con dispositivos y servicios reales de las que usan muestras o procesos de prueba.
