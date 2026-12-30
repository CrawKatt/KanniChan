# Changelog

[English](CHANGELOG.md) | **Español** | [日本語](CHANGELOG.ja.md)

Todos los cambios importantes de KanniChan se anotan aquí. El formato sigue
[Keep a Changelog](https://keepachangelog.com/es-ES/1.1.0/) y las versiones siguen
[Semantic Versioning](https://semver.org/lang/es/).

## [0.6.0] - 2026-12-30

### Añadido

- En Ajustes puedes elegir entre Whisper y TinyASR para los modos Streamer y Overlay. Whisper sigue siendo el motor predeterminado. TinyASR usa la CPU y requiere una descarga de unos 77 MB.
- Activa «Transcripción en vivo» con cualquiera de los dos motores para ver el texto mientras hablas. El texto puede cambiar hasta que termines la frase. KanniChan traduce cada frase completa en segundo plano mientras sigue escuchando.

### Cambiado

- La aplicación y OBS reciben los subtítulos en cuanto cambia el texto. Si llega la traducción de la frase anterior mientras sigues hablando, aparece junto a su original sin borrar la frase en curso.

## [0.5.0] - 2026-12-11

### Cambiado

- La traducción usa los nuevos modelos Hy-MT3 de Tencent (Hy-MT3-7B y Hy-MT3-1.8B), con menos errores y omisiones. En el primer arranque tras actualizar, el asistente descarga el modelo nuevo; se mantiene el tamaño que tenías elegido.

## [0.4.0] - 2026-11-16

### Añadido

- Ajuste nuevo «Idioma de tu voz»: si siempre hablas el mismo idioma, Whisper no tiene que detectarlo y hace la mitad de trabajo por frase.

### Cambiado

- Menos carga sobre los juegos durante el stream: Whisper usa flash attention, KanniChan corre con prioridad por debajo de lo normal en Windows y la vista del Modo Streamer ya no se redibuja si no cambia nada.
- Ollama, cuando lo arranca KanniChan, mantiene el modelo cargado en vez de recargarlo tras 5 minutos sin uso, y reserva memoria solo para un contexto corto y una petición.

### Corregido

- Con el modelo HY-MT1.5-1.8B elegido, KanniChan ya no abre el asistente de instalación en cada arranque como si faltara el modelo.

## [0.3.0] - 2026-11-15

### Añadido

- Modo Overlay: muestra los subtítulos encima de la pantalla, sin OBS, para compartir pantalla en Discord. En Ajustes se elige en qué pantalla aparecen.
- Actualizaciones automáticas en Windows: KanniChan avisa cuando hay una versión nueva y se actualiza con un botón. La descarga se verifica antes de instalarla.
- Este changelog, en inglés, español y japonés. Las notas de cada versión en GitHub salen de aquí.

## [0.2.0] - 2026-11-14

### Añadido

- Estilo de los subtítulos configurable: tamaño, contorno, color del texto, color del contorno y furigana. Los cambios se ven en OBS al momento.
- Detección de voz con Silero VAD: los aplausos, golpes y ruidos de fondo ya no se convierten en texto. Ajuste nuevo «Detección de voz».
- Carpeta de instalación de los componentes configurable, en el asistente y en Ajustes.

## [0.1.0] - 2026-11-13

### Añadido

- Traductor español ⇄ japonés local con Ollama, con Hunyuan-MT 7B o HY-MT 1.5 1.8B.
- Japonés siempre con furigana.
- Lectura en voz alta con VOICEVOX (japonés, voz configurable) y Piper (español).
- Modo Streamer: reconocimiento de voz con Whisper, traducción y subtítulos para OBS como fuente de navegador.
- Asistente de instalación de dependencias en el primer arranque y en Ajustes.
- Interfaz en español, inglés y japonés según el idioma del sistema.
- Versiones para Windows con NVIDIA (CUDA) y AMD (Vulkan). El runtime de CUDA se descarga desde NVIDIA en vez de ir incluido.

[0.6.0]: https://github.com/CrawKatt/KanniChan/compare/v0.5.0...v0.6.0
[0.5.0]: https://github.com/CrawKatt/KanniChan/compare/v0.4.0...v0.5.0
[0.4.0]: https://github.com/CrawKatt/KanniChan/compare/v0.3.0...v0.4.0
[0.3.0]: https://github.com/CrawKatt/KanniChan/compare/v0.2.0...v0.3.0
[0.2.0]: https://github.com/CrawKatt/KanniChan/compare/v0.1.0...v0.2.0
[0.1.0]: https://github.com/CrawKatt/KanniChan/releases/tag/v0.1.0
