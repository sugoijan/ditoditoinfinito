//! A well-behaved source that keeps songs in a store of its own
//! (`ddi_source_test_plugins::keeper`): the host's and the game's tests'
//! model of the `managed` delivery. Installed under another name (its
//! executable's file stem), it says it is that plugin; under a name
//! beginning `addressed`, it is reached by a work's address alone
//! (`ByAddress`).

fn main() {
    let stem = std::env::current_exe()
        .ok()
        .and_then(|p| p.file_stem().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_default();
    match stem.as_str() {
        "" | "ddi-keeping-source" => {
            ddi_source_sdk::main(ddi_source_test_plugins::keeper::keeper())
        }
        // Reached by a work's address alone (round DN3).
        id if id.starts_with("addressed") => ddi_source_sdk::main(
            ddi_source_test_plugins::keeper::ByAddress(Box::leak(id.to_string().into_boxed_str())),
        ),
        id => ddi_source_sdk::main(ddi_source_test_plugins::keeper::KeeperAs(Box::leak(
            id.to_string().into_boxed_str(),
        ))),
    }
}
