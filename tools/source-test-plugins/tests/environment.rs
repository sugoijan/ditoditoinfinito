//! A plugin is started without the game's secrets or testing switches
//! (code review 2: it inherited the game's whole environment, the admin
//! share token `DDI_SHARE_TOKEN` included): every `DDI_` variable left
//! out, what a program needs to run (`PATH`, `HOME`, …) kept. A test
//! binary of its own, so that setting the token touches no other test.

use std::collections::BTreeSet;
use std::time::{Duration, Instant};

use ddi_source_host::host::{Event, Request};
use ddi_source_host::installed::{Found, discover, platform};
use ddi_source_host::store::{Store, StoreLimits};
use ddi_source_host::{Host, HostConfig};

const EXAMPLE: &str = env!("CARGO_BIN_EXE_ddi-example-source");

#[test]
fn a_plugin_is_given_none_of_the_games_own_variables() {
    // SAFETY: this binary's only test, set before any thread of its own
    // starts or a process is spawned.
    unsafe {
        std::env::set_var("DDI_SHARE_TOKEN", "not-for-plugins");
        std::env::set_var("ddi_lower_case", "not-for-plugins");
    }
    let root = std::env::temp_dir().join(format!("ddi-plugin-env-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let plugins = root.join("data/plugins");
    let bin = plugins.join("example/bin").join(platform());
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::copy(EXAMPLE, bin.join(format!("example{}", std::env::consts::EXE_SUFFIX))).unwrap();
    std::fs::write(
        plugins.join("example/plugin.toml"),
        "id = \"example\"\nname = { en = \"example\" }\npublisher = \"Tests\"\nversion = \"1.0.0\"\nprotocol = [1]\nexecutable = \"example\"\ncapabilities = [\"input\", \"search\", \"filters\", \"browse\", \"metadata\", \"fetch\"]\ninputs = [\"url\"]\n",
    )
    .unwrap();
    let installed = discover(&plugins)
        .into_iter()
        .map(|f| match f {
            Found::Plugin(p) => p,
            Found::Refused { dir, problem } => panic!("{dir:?}: {problem:?}"),
        })
        .collect();
    let config = HostConfig::new(root.join("cache/plugins"), root.join("data/plugin-data"));
    let store = Store::open(root.join("cache/sources"), StoreLimits::default()).shared();
    let on: BTreeSet<String> = ["example".to_string()].into();
    let mut host = Host::new(config, installed, &on, store, None);
    let op = host.request(
        "example",
        Request::Describe {
            item: "environment".into(),
        },
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    let title = loop {
        assert!(Instant::now() < deadline, "no answer");
        match host.wait_event(Duration::from_millis(50)) {
            Some(Event::Item { op: o, item }) if o == op => break item.title,
            Some(e) if e.ends() == Some(op) => panic!("{e:#?}"),
            _ => {}
        }
    };
    let home = std::env::var_os("HOME").is_some();
    assert_eq!(title, format!("PATH=true HOME={home} DDI="), "{title}");
    host.shutdown();
    let _ = std::fs::remove_dir_all(&root);
}
