fn main() {
    // La UI se incrusta en el binario: si cambia, hay que recompilar.
    // En un clon recien hecho la carpeta no existe todavia; se crea vacia para
    // que el proyecto compile aunque la UI no se haya construido.
    let dist = std::path::Path::new("../../ui/dist");
    let _ = std::fs::create_dir_all(dist);
    println!("cargo:rerun-if-changed=../../ui/dist");
}
