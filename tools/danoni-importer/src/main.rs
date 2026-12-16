fn main() {
    let result = (|| {
        match std::env::args().skip(1).collect::<Vec<_>>().as_slice() {
            // As the game's plugin host starts a plugin: from its folder,
            // the runtime beside the program's `bin/`.
            [] => ddi_source_sdk::main(ddi_danoni_importer::plugin::Plugin::new(
                ddi_danoni_importer::plugin::runtime_here()?,
            )),
            [arg] if arg == "--stdio" => {
                let runtime = ddi_danoni_importer::runtime_path(&std::env::current_exe()?)?;
                ddi_danoni_importer::serve(std::io::stdin(), std::io::stdout(), runtime)
            }
            [arg] if arg == "--check-bundle" => {
                let runtime = ddi_danoni_importer::runtime_path(&std::env::current_exe()?)?;
                ddi_danoni_importer::check_runtime(&runtime)
                    .map_err(|e| std::io::Error::other(format!("{}: {}", e.code, e.message)))
            }
            _ => Err(std::io::Error::other(
                "Usage: ddi-danoni-importer [--stdio|--check-bundle]",
            )),
        }
    })();
    if let Err(error) = result {
        eprintln!("DanOni importer: {error}");
        std::process::exit(1);
    }
}
