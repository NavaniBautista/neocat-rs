# NeoCat · Plan de construcción

**Objetivo.** Que puedas abrir una carpeta, hablarle a Neo en español de México y revisar, ejecutar y verificar cambios junto a él. El programa, el agente, el editor, la política de permisos y el dibujo del gato nacen aquí, en Rust. El comando será `neo`. Conservarás tu instalación y el historial de [neocat](https://github.com/NavaniBautista/neocat) por separado.

## Decisiones de partida

- Un binario para Linux y WSL2 con una terminal interactiva y comandos para scripts. Sin OpenCode, Pi, Node ni otro agente intermediario.
- Qwen3.6 local a través de llama.cpp. Posibilidad de usar el modelo GGUF sin levantar un servidor. NVIDIA solo si se elige expresamente. Ni los pesos ni las credenciales entran en Git.
- El gato recibe la pregunta, escucha, sigue las herramientas, presenta cada permiso y distingue un trabajo terminado de un fallo. Un dibujo nuevo conserva el pelaje naranja y el hocico blanco. El texto mantiene su significado con movimiento reducido y en terminales estrechas.
- Los datos personales de cada carpeta viven fuera del repositorio. Solo una acción explícita de teclado autoriza un cambio. Un dictado, una sugerencia del modelo o un archivo del proyecto jamás conceden permiso.

## Orden de trabajo y pruebas de aceptación

1. **Fundamentos.** Configuración de usuario, diagnóstico y sesiones recuperables por proyecto. Probar reinicios, separaciones de carpetas y errores sin perder el historial.
2. **Agente.** Conectar modelo, historial y herramientas de lectura, búsqueda, edición y pruebas. Mostrar la propuesta, validar rutas y comparar de nuevo el archivo antes de guardar. Probar rechazo, cancelación y edición concurrente.
3. **Gentleman.** Ofrecer memoria local y conexión con Engram, descubrimiento de skills, trabajo recuperable con objetivos y evidencias, revisión con GGA y herramientas MCP configuradas. Probar los contratos con procesos aislados y distinguir las integraciones externas disponibles.
4. **Experiencia de Neo.** Integrar la conversación, el editor, los gestos, el dictado con Whisper, el selector de modelo, los permisos y los atajos. Ensayar con teclado, ratón, textos largos, terminales pequeñas y animación desactivada.
5. **Entrega.** Recorrer el ciclo completo en un proyecto de prueba, ejecutar formato, análisis estático y pruebas, documentar las limitaciones observadas, incluir vistas reproducibles y verificar el árbol publicado en el repositorio privado.

## Referencias y límites

El [panel original](https://github.com/NavaniBautista/neocat#el-panel) define los gestos y el dictado. [Gentle AI](https://github.com/Gentleman-Programming/gentle-ai) configura agentes compatibles. Neo implementará su propia adaptación de ODD y el registro de evidencia. [Engram](https://github.com/Gentleman-Programming/engram), [Gentleman Skills](https://github.com/Gentleman-Programming/Gentleman-Skills) y [Guardian Angel](https://github.com/Gentleman-Programming/gentleman-guardian-angel) aportan contratos de integración independientes. [Gentle Shell](https://github.com/Gentleman-Programming/gentle-shell) es una referencia de experiencia. Este proyecto es independiente y no aspira a ser una distribución oficial.

El alcance inicial se mide contra las funciones utilizables de neocat. El plan experimental de su repositorio, incluidas las pruebas de larga duración en Windows y el reconocimiento de una palabra de activación, requiere validación aparte. Aquí la captura comienza por decisión tuya.
