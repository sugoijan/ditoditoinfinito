//! Round DW: the Details dialogs (a controller's, Settings → Controls;
//! a source plugin's, Settings → Songs) as laid out, recorded: every part
//! each draws (its rect, its text, its color, so the gaps between
//! paragraphs too) at the Basic and the Advanced level, in English and
//! Japanese, wide and narrow, before and after Copy (the shell saying the
//! text is on the clipboard); as text through
//! [`crate::testing::rounded`], kept as a hash a case. Recorded before the
//! two became one dialog (`dialog::DetailsDialog`), which draws them the
//! same.

use std::hash::{Hash, Hasher};

use ddi_engine::ConnectedPad;
use ddi_l10n::UiText;

use super::options_pad_details::PadDetails;
use super::options_plugins::sample_view;
use crate::controller_hints::{MappingFrom, PadFacts};
use crate::screens::test_kit::env;
use crate::testing::Harness;
use crate::{PointerKind, TextMode};

/// The controllers whose Details are recorded: a standard pad with its
/// facts, a dance pad unmapped, one with no facts.
fn pads() -> Vec<PadDetails> {
    let pad = |id: &str, standard: bool| ConnectedPad {
        vendor_product: None,
        id: id.into(),
        index: 0,
        standard,
    };
    vec![
        PadDetails {
            name: UiText::data("Xbox Wireless Controller"),
            pad: pad(
                "Xbox Wireless Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b13)",
                true,
            ),
            connected: 1,
            facts: Some(PadFacts {
                mapping: MappingFrom::Browser,
                buttons: Some(17),
                axes: Some(4),
            }),
        },
        PadDetails {
            name: UiText::data("Dance pad"),
            pad: pad("Dance pad (Vendor: 0b43 Product: 0003)", false),
            connected: 2,
            facts: Some(PadFacts {
                mapping: MappingFrom::Unmapped,
                buttons: None,
                axes: None,
            }),
        },
        PadDetails {
            name: UiText::data("8Bitdo SF30 Pro"),
            pad: pad("8Bitdo SF30 Pro", false),
            connected: 0,
            facts: None,
        },
    ]
}

/// A dialog recorded.
enum Case {
    Pad(PadDetails),
    Plugin(super::options_plugins::PluginView),
}

/// Each case's record: `(case, hash of what it drew)`.
fn records() -> Vec<(String, String)> {
    let was = ddi_l10n::advanced();
    let mut cases: Vec<(String, Case)> = Vec::new();
    for (i, d) in pads().into_iter().enumerate() {
        cases.push((format!("pad{i}"), Case::Pad(d)));
    }
    for (i, p) in sample_view().plugins.into_iter().enumerate() {
        cases.push((format!("plugin{i}"), Case::Plugin(p)));
    }
    let mut out = Vec::new();
    for lang in ["en", "ja"] {
        assert!(ddi_l10n::set_language(lang));
        for advanced in [false, true] {
            ddi_l10n::set_advanced(advanced);
            for size in [super::DESIGN, [390.0, 844.0]] {
                for (name, case) in &cases {
                    let mut h = Harness::new(super::DESIGN, size, 1.0, TextMode::Own);
                    match case {
                        Case::Pad(d) => h.push(super::options_pad_details::dialog(env(), d.clone())),
                        Case::Plugin(p) => h.push(super::options_plugins::dialog(env(), p.clone())),
                    }
                    h.run(1.0);
                    let level = if advanced { "advanced" } else { "basic" };
                    let case = format!("{name} {lang} {level} {}x{}", size[0], size[1]);
                    out.push((case.clone(), hash(&h)));
                    // Copied: the shell says the text is on the clipboard.
                    h.tap(PointerKind::Mouse, "Copy");
                    h.ui.broadcast(crate::Message::new(crate::request::TEXT_COPIED));
                    h.run(1.0);
                    out.push((format!("{case} copied"), hash(&h)));
                }
            }
        }
    }
    ddi_l10n::set_advanced(was);
    assert!(ddi_l10n::set_language("en"));
    out
}

fn hash(h: &Harness) -> String {
    let mut s = std::collections::hash_map::DefaultHasher::new();
    crate::testing::rounded(&format!("{:?}", h.drawn)).hash(&mut s);
    format!("{:016x}", s.finish())
}

#[test]
fn the_details_dialogs_are_laid_out_as_recorded() {
    let got: Vec<String> = records()
        .into_iter()
        .map(|(case, hash)| format!("{case} {hash}"))
        .collect();
    let want: Vec<&str> = RECORDED.lines().filter(|l| !l.is_empty()).collect();
    if got != want {
        panic!("recorded:\n{}", got.join("\n"));
    }
}

/// What the dialogs drew before they became one.
const RECORDED: &str = "\
pad0 en basic 1280x720 165a380a7b165d4d
pad0 en basic 1280x720 copied 912b0752b75f7682
pad1 en basic 1280x720 28d2d6c14ffaf8b7
pad1 en basic 1280x720 copied 71b85b6d0e17d5f5
pad2 en basic 1280x720 fb04ffa05799db42
pad2 en basic 1280x720 copied 16f783cfb0974406
plugin0 en basic 1280x720 969a1032de3d08fd
plugin0 en basic 1280x720 copied 6ef5527f5e1e0d4c
plugin1 en basic 1280x720 13715b4e18f10546
plugin1 en basic 1280x720 copied 71b1340f9959007c
plugin2 en basic 1280x720 92bed5e31923e937
plugin2 en basic 1280x720 copied 662cb5fed42b705f
plugin3 en basic 1280x720 58add40d4be92ffb
plugin3 en basic 1280x720 copied cd3da7076770f5eb
plugin4 en basic 1280x720 df4f0d9f19ed7caf
plugin4 en basic 1280x720 copied bc19ec7801a179ba
plugin5 en basic 1280x720 c01e2561e7d10005
plugin5 en basic 1280x720 copied dc800df0a8f1caa8
plugin6 en basic 1280x720 2f31f324c4d4d27e
plugin6 en basic 1280x720 copied 34043755eac97566
plugin7 en basic 1280x720 e59e004dc6667106
plugin7 en basic 1280x720 copied 511c7ccc59a91beb
pad0 en basic 390x844 fb4d3a222cf3526f
pad0 en basic 390x844 copied cd366104aafc7c94
pad1 en basic 390x844 963ffb19a2972a8e
pad1 en basic 390x844 copied 0698fbebf2190e9c
pad2 en basic 390x844 3356a382faf76b4a
pad2 en basic 390x844 copied d60c75cf974e69b9
plugin0 en basic 390x844 b4808d571b138a4d
plugin0 en basic 390x844 copied 8cff89775a692c56
plugin1 en basic 390x844 d4535f733f34d501
plugin1 en basic 390x844 copied c41801e5e15ec643
plugin2 en basic 390x844 6df9148737dabcf4
plugin2 en basic 390x844 copied f922afda53a90c8b
plugin3 en basic 390x844 1886fa1e877e59ac
plugin3 en basic 390x844 copied 4674f6df752dea29
plugin4 en basic 390x844 854792b2a520c78c
plugin4 en basic 390x844 copied eb9b7dee81dc18be
plugin5 en basic 390x844 60043ecf08337cbb
plugin5 en basic 390x844 copied 6afcef905d53dfaa
plugin6 en basic 390x844 323682d6b69ac798
plugin6 en basic 390x844 copied 8922e06e80529697
plugin7 en basic 390x844 0d25a308526a7ebe
plugin7 en basic 390x844 copied 585253891584f1ba
pad0 en advanced 1280x720 165a380a7b165d4d
pad0 en advanced 1280x720 copied 912b0752b75f7682
pad1 en advanced 1280x720 28d2d6c14ffaf8b7
pad1 en advanced 1280x720 copied 71b85b6d0e17d5f5
pad2 en advanced 1280x720 fb04ffa05799db42
pad2 en advanced 1280x720 copied 16f783cfb0974406
plugin0 en advanced 1280x720 969a1032de3d08fd
plugin0 en advanced 1280x720 copied 6ef5527f5e1e0d4c
plugin1 en advanced 1280x720 13715b4e18f10546
plugin1 en advanced 1280x720 copied 71b1340f9959007c
plugin2 en advanced 1280x720 92bed5e31923e937
plugin2 en advanced 1280x720 copied 662cb5fed42b705f
plugin3 en advanced 1280x720 58add40d4be92ffb
plugin3 en advanced 1280x720 copied cd3da7076770f5eb
plugin4 en advanced 1280x720 df4f0d9f19ed7caf
plugin4 en advanced 1280x720 copied bc19ec7801a179ba
plugin5 en advanced 1280x720 c01e2561e7d10005
plugin5 en advanced 1280x720 copied dc800df0a8f1caa8
plugin6 en advanced 1280x720 2f31f324c4d4d27e
plugin6 en advanced 1280x720 copied 34043755eac97566
plugin7 en advanced 1280x720 e59e004dc6667106
plugin7 en advanced 1280x720 copied 511c7ccc59a91beb
pad0 en advanced 390x844 fb4d3a222cf3526f
pad0 en advanced 390x844 copied cd366104aafc7c94
pad1 en advanced 390x844 963ffb19a2972a8e
pad1 en advanced 390x844 copied 0698fbebf2190e9c
pad2 en advanced 390x844 3356a382faf76b4a
pad2 en advanced 390x844 copied d60c75cf974e69b9
plugin0 en advanced 390x844 b4808d571b138a4d
plugin0 en advanced 390x844 copied 8cff89775a692c56
plugin1 en advanced 390x844 d4535f733f34d501
plugin1 en advanced 390x844 copied c41801e5e15ec643
plugin2 en advanced 390x844 6df9148737dabcf4
plugin2 en advanced 390x844 copied f922afda53a90c8b
plugin3 en advanced 390x844 1886fa1e877e59ac
plugin3 en advanced 390x844 copied 4674f6df752dea29
plugin4 en advanced 390x844 854792b2a520c78c
plugin4 en advanced 390x844 copied eb9b7dee81dc18be
plugin5 en advanced 390x844 60043ecf08337cbb
plugin5 en advanced 390x844 copied 6afcef905d53dfaa
plugin6 en advanced 390x844 323682d6b69ac798
plugin6 en advanced 390x844 copied 8922e06e80529697
plugin7 en advanced 390x844 0d25a308526a7ebe
plugin7 en advanced 390x844 copied 585253891584f1ba
pad0 ja basic 1280x720 32c7113fc065e2eb
pad0 ja basic 1280x720 copied 0ee6fd1956cc5279
pad1 ja basic 1280x720 9e3e2f9b6eb7456d
pad1 ja basic 1280x720 copied 3c2d2a038512ec95
pad2 ja basic 1280x720 7f5feff84599905a
pad2 ja basic 1280x720 copied 1d7bdcc425aa8054
plugin0 ja basic 1280x720 398e414e6ff6b8f0
plugin0 ja basic 1280x720 copied 236d18a66fad5924
plugin1 ja basic 1280x720 7e44aaaea31c8adb
plugin1 ja basic 1280x720 copied f15e9e142222ca1b
plugin2 ja basic 1280x720 db120a2f5f600ea9
plugin2 ja basic 1280x720 copied ee1dbb51b2aff9a4
plugin3 ja basic 1280x720 ddbb2e750a393809
plugin3 ja basic 1280x720 copied c7660a044a086ffc
plugin4 ja basic 1280x720 0071b596a882e011
plugin4 ja basic 1280x720 copied 542646450f0d7475
plugin5 ja basic 1280x720 e1d81df53eab63e5
plugin5 ja basic 1280x720 copied b57774d612217a7c
plugin6 ja basic 1280x720 6415485ccb04c42c
plugin6 ja basic 1280x720 copied f18a73cb62c15eb8
plugin7 ja basic 1280x720 ca8e79bffde45019
plugin7 ja basic 1280x720 copied add60db9e2957122
pad0 ja basic 390x844 7bc7a101b10ee2e8
pad0 ja basic 390x844 copied 652dbb3a445dbd44
pad1 ja basic 390x844 6a5d31a28e54ed62
pad1 ja basic 390x844 copied ff61f1dbcda91699
pad2 ja basic 390x844 83b9fbdb829f80b5
pad2 ja basic 390x844 copied e07d174c76b0a247
plugin0 ja basic 390x844 5ea2c1df8567c8d2
plugin0 ja basic 390x844 copied def7573713838510
plugin1 ja basic 390x844 325f2aa74527bff3
plugin1 ja basic 390x844 copied b78f62daf329569f
plugin2 ja basic 390x844 7f3890efbf536770
plugin2 ja basic 390x844 copied 441bf4f5a978fe90
plugin3 ja basic 390x844 e8246e7812f02606
plugin3 ja basic 390x844 copied 01f86211ce26d6de
plugin4 ja basic 390x844 6c76585556fe9556
plugin4 ja basic 390x844 copied 79fea6b4acb829c9
plugin5 ja basic 390x844 4ec46cd1133aa26c
plugin5 ja basic 390x844 copied ffd983f95d890f3e
plugin6 ja basic 390x844 7365fd0426ea4a38
plugin6 ja basic 390x844 copied 62736d55a4fe2b6c
plugin7 ja basic 390x844 977205cb08fe349e
plugin7 ja basic 390x844 copied 52d69998018209c1
pad0 ja advanced 1280x720 32c7113fc065e2eb
pad0 ja advanced 1280x720 copied 0ee6fd1956cc5279
pad1 ja advanced 1280x720 9e3e2f9b6eb7456d
pad1 ja advanced 1280x720 copied 3c2d2a038512ec95
pad2 ja advanced 1280x720 7f5feff84599905a
pad2 ja advanced 1280x720 copied 1d7bdcc425aa8054
plugin0 ja advanced 1280x720 398e414e6ff6b8f0
plugin0 ja advanced 1280x720 copied 236d18a66fad5924
plugin1 ja advanced 1280x720 7e44aaaea31c8adb
plugin1 ja advanced 1280x720 copied f15e9e142222ca1b
plugin2 ja advanced 1280x720 db120a2f5f600ea9
plugin2 ja advanced 1280x720 copied ee1dbb51b2aff9a4
plugin3 ja advanced 1280x720 ddbb2e750a393809
plugin3 ja advanced 1280x720 copied c7660a044a086ffc
plugin4 ja advanced 1280x720 0071b596a882e011
plugin4 ja advanced 1280x720 copied 542646450f0d7475
plugin5 ja advanced 1280x720 e1d81df53eab63e5
plugin5 ja advanced 1280x720 copied b57774d612217a7c
plugin6 ja advanced 1280x720 6415485ccb04c42c
plugin6 ja advanced 1280x720 copied f18a73cb62c15eb8
plugin7 ja advanced 1280x720 ca8e79bffde45019
plugin7 ja advanced 1280x720 copied add60db9e2957122
pad0 ja advanced 390x844 7bc7a101b10ee2e8
pad0 ja advanced 390x844 copied 652dbb3a445dbd44
pad1 ja advanced 390x844 6a5d31a28e54ed62
pad1 ja advanced 390x844 copied ff61f1dbcda91699
pad2 ja advanced 390x844 83b9fbdb829f80b5
pad2 ja advanced 390x844 copied e07d174c76b0a247
plugin0 ja advanced 390x844 5ea2c1df8567c8d2
plugin0 ja advanced 390x844 copied def7573713838510
plugin1 ja advanced 390x844 325f2aa74527bff3
plugin1 ja advanced 390x844 copied b78f62daf329569f
plugin2 ja advanced 390x844 7f3890efbf536770
plugin2 ja advanced 390x844 copied 441bf4f5a978fe90
plugin3 ja advanced 390x844 e8246e7812f02606
plugin3 ja advanced 390x844 copied 01f86211ce26d6de
plugin4 ja advanced 390x844 6c76585556fe9556
plugin4 ja advanced 390x844 copied 79fea6b4acb829c9
plugin5 ja advanced 390x844 4ec46cd1133aa26c
plugin5 ja advanced 390x844 copied ffd983f95d890f3e
plugin6 ja advanced 390x844 7365fd0426ea4a38
plugin6 ja advanced 390x844 copied 62736d55a4fe2b6c
plugin7 ja advanced 390x844 977205cb08fe349e
plugin7 ja advanced 390x844 copied 52d69998018209c1
";
