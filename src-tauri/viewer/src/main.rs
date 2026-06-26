fn main() {
    let Some(path) = std::env::args().nth(1) else {
        eprintln!("Usage: imagemanager-viewer <image-path>");
        std::process::exit(2);
    };

    if let Err(err) = imagemanager_lib::core::native_viewer::run_native_lightbox(
        path,
        imagemanager_lib::core::decoder::DecoderRegistry::with_defaults(),
    ) {
        eprintln!("{err}");
        std::process::exit(1);
    }
}
