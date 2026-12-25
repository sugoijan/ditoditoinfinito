//! The bundled skins in every change the game offers.
mod common;

use std::collections::HashMap;

use ddi_chart::Layout;
use ddi_noteskin::params::{Declared, Kind, Value, Values};
use ddi_render::noteskin::NoteLayer;

fn values(p: &ddi_noteskin::params::Parameter) -> Vec<Value> {
    match &p.kind {
        Kind::Choice(c) => c.iter().map(|c| Value::Text(c.id.clone())).collect(),
        Kind::Toggle => vec![Value::Bool(true), Value::Bool(false)],
        k => panic!("{k:?}"),
    }
}

#[test]
fn study() {
    common::indexes();
    let skins = ddi_desktop::library::noteskins::bundled();
    let folders = ddi_desktop::play::skins::folders(&skins);
    let only = std::env::var("ONLY").unwrap_or_default();
    let mut seen: HashMap<u64, Vec<(String, Vec<u32>, Vec<String>)>> = HashMap::new();
    let (mut loads, mut none, mut bare, mut drawn) = (0, 0, 0, 0);
    let started = std::time::Instant::now();
    for s in &skins {
        if !s.key().contains(&only) { continue; }
        let declared = Declared::of_skin(&folders, &s.game, &s.name);
        let mut combos = vec![Values::new()];
        for p in &declared.parameters {
            combos = combos.iter().flat_map(|c| values(p).into_iter().map(move |v| {
                let mut c = c.clone(); c.insert(p.name.clone(), v); c
            })).collect();
        }
        for id in Layout::builtin_ids() {
            let layout = Layout::builtin(&id).unwrap();
            let settings = ddi_ui::state::settings::Settings::default();
            let strip = ddi_ui::screens::prompt_controls::Controls::new(&layout, &settings).diagram_layout();
            let song = ddi_engine::demo::song(&id, 120.0).unwrap();
            for (which, layout) in [("play", &layout), ("diagram", &strip)] {
            for reverse in [false, true] { for shocks in [false, true] { for ddi in [false, true] {
                // Every combination where the layout is dance's own; else each value on its own.
                for c in &combos {
                    let off = declared.parameters.iter().filter(|p| c[&p.name] != p.default).count();
                    let whole = id == "dance-single" && which == "play" && !reverse && ddi;
                    if !whole && off > 1 { continue; }
                    let mut env = ddi_noteskin::lua::chart_env(&song, &song.charts[0], layout, reverse);
                    env.shocks = shocks; env.params = c.clone();
                    env.judgment_colors = ddi_render::noteskin::judgment_colors(if ddi { ddi_engine::rules::colors::Palette::Ddi } else { ddi_engine::rules::colors::Palette::StepMania });
                    loads += 1;
                    let Some(mut p) = ddi_desktop::play::skins::prepare(&s.key(), layout, env, &skins) else { none += 1; continue };
                    let keys = p.play.texture_keys().to_vec();
                    let up: Vec<bool> = keys.iter().zip(&p.images).map(|(k, i)| matches!(k, ddi_noteskin::build::TextureKey::BuiltIn(_)) || i.is_some()).collect();
                    let missing = p.play.notes.iter().filter(|n| n.contains("could not be drawn") || n.contains("no component")).count();
                    bare += missing + (0..up.len()).filter(|&i| !up[i] && !p.report.images.iter().any(|c| matches!(&keys[i], ddi_noteskin::build::TextureKey::Skin { path, .. } if *path == c.path) && matches!(c.outcome, ddi_noteskin::report::Outcome::Shared(_)))).count();
                    drawn += p.report.images.len();
                    let key = p.play.content_key(&up).expect("known pixels");
                    for (i, up) in up.iter().enumerate() { if *up { p.play.set_texture(i, i as u32); } }
                    let packed = p.play.atlas_textures().to_vec();
                    let what = format!("{} {id} {which} reverse={reverse} shocks={shocks} ddi={ddi} {c:?}", s.key());
                    let of = seen.entry(key).or_default();
                    match of.iter_mut().find(|o| o.1 == packed) {
                        Some(o) => o.2.push(what),
                        None => of.push((what.clone(), packed, vec![what])),
                    }
                }
            }}}}
            println!("{} {id}: {loads} loads ({none} none), {} keys, {:?}", s.key(), seen.len(), started.elapsed());
        }
    }
    println!("{bare} textures without an image or notes of one missing; {drawn} images read or drawn");
    let shared = seen.values().filter(|v| v.iter().map(|o| o.2.len()).sum::<usize>() > 1).count();
    let differ: Vec<_> = seen.values().filter(|v| v.len() > 1).collect();
    println!("{loads} loads, {none} none, {} keys, {shared} of more than one load, {} with differing packed sets", seen.len(), differ.len());
    for v in differ.iter().take(6) { for o in v.iter() { println!("  {} loads, packed {:?}, as {}", o.2.len(), o.1, o.0); } println!(); }
}
