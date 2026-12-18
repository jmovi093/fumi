# Arquitectura

```
 ui/ (React)  ---HTTP+token--->  fumi-server (axum)
                                      |
 desktop/ (Tauri) -- levanta ---------+
                                      v
 fumi-cli ----------------------->  fumi-core  --->  red (reqwest), QuickJS
                                      |
                                      v
                                   fumi-lang  <--->  archivos .bru
```

- **Los archivos son la verdad.** No hay base de datos. La UI lee del disco y escribe al disco;
  un agente o un editor pueden cambiar la coleccion y la UI se actualiza.
- **Una sola logica.** CLI, servidor y escritorio usan el mismo `fumi-core`, asi una peticion
  se comporta igual en todos lados.
- **Escritorio delgado.** Tauri solo arranca el servidor en un puerto local y abre la UI.
  No hay una segunda API que mantener.
- Estado que NO va en la coleccion (secretos, preferencias): `~/.config/fumi/`.
