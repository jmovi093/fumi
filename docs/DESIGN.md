# Diseno de la interfaz

Base: skills `emil-design-eng`, `apple-design`, `ui-cheatsheet`, `performance-cheatsheet` y `pick-ui-library`.

## Principios
- Herramienta de uso intensivo: densa, rapida, calmada. La respuesta es la protagonista.
- **Nada se anima en acciones de teclado** (enviar, paleta, cambiar pestana, atajos).
- Lo que se anima (menus, dialogos, toasts): solo `transform`/`opacity`, ease-out fuerte,
  menos de 200ms (dialogos 220ms), salida mas rapida que entrada.
- Menus escalan desde su disparador; dialogos desde el centro. Nunca desde `scale(0)`.
- Todo lo presionable: `scale(0.97)` en `:active`. Hover solo con `@media (hover: hover)`.
- Respuesta inmediata al presionar Enviar, con estado cancelable.
- `prefers-reduced-motion` y `prefers-contrast` respetados.
- Numeros (tiempo, tamano, estado) con `tabular-nums`.
- Cada pantalla vacia dice que hacer a continuacion.
- Errores junto a lo que fallo, en lenguaje directo.

## Tokens
- Tipografia: fuente del sistema; monoespaciada del sistema para codigo. Base 13px.
  Titulos con tracking negativo; etiquetas pequenas sin mayusculas forzadas.
- Espaciado en multiplos de 4. Radios 6 (controles) y 10 (paneles flotantes).
- Superficies planas separadas por tono; bordes de 1px muy suaves. Sombra solo en lo flotante.
- Tema claro y oscuro siguiendo el sistema, con conmutador.
- Un solo acento (verde jade). Los colores de metodo y estado son semanticos y no se usan para decorar.

## Librerias
base-ui (menus, dialogos, tooltips, select), cmdk (paleta), sonner (toasts), lucide-react (iconos),
zustand (estado), clsx. CodeMirror 6 para editores (no esta en la lista curada; no hay alternativa ahi).
