# Firu de escritorio

Envoltorio Tauri: levanta el servidor de `firu serve` en un puerto libre de `127.0.0.1` y lo muestra
en una ventana. Abre `Documentos/Firu` (o `~/Firu` si no hay carpeta de documentos), la última carpeta elegida (Archivo, Abrir carpeta) o la que
se pase como argumento.

Antes de compilar, construir la interfaz (`cd ui && npm run build`).

```bash
cargo install tauri-cli --version "^2" --locked
cd desktop && cargo tauri build                        # en Windows
cargo tauri build --target x86_64-pc-windows-gnu       # desde Linux, con mingw-w64 y nsis
```

Con `CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=x86_64-w64-mingw32-gcc`. El NSIS 3.08 de Debian 12 no
trae `Win/RestartManager.nsh`: copiar `/usr/share/nsis` a otra carpeta, agregar ese archivo desde el
repositorio oficial de NSIS y apuntar `NSISDIR` a la copia.
