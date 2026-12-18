# Cargar con:  source scripts/env.sh
# En jmvserver /home tiene poco espacio: toolchain y compilados viven en /mnt/data/dev.
# En otra maquina (sin /mnt/data) no hace falta nada: se usa la instalacion normal de Rust.
if [ -d /mnt/data/dev/cargo ]; then
  export RUSTUP_HOME=/mnt/data/dev/rustup
  export CARGO_HOME=/mnt/data/dev/cargo
  export CARGO_TARGET_DIR=/mnt/data/dev/target/fumi
  export PATH="$CARGO_HOME/bin:$PATH"
fi
