//! One copy of a skin's textures where several were made
//! (`ddi_render::skin_store`), on this machine's GPU: a room's stage's
//! start prompt's diagram readied as the stage's own skin, so that the
//! play adopts its copy, drawing the same diagram as before; atlas pages
//! only as tall as their images need, drawing the same pictures as square
//! ones; a preview's next variant of its skin drawn from the copy of the
//! one before, and a play's view's from its own; a load that repeats an
//! image never drawing it from the page another load packed it into; and
//! a skin readied ahead found by the next to want it. Skipped where there
//! is no GPU adapter (CI).

mod common;

use std::rc::Rc;

use ddi_chart::Layout;
use ddi_desktop::field_preview::Field;
use ddi_desktop::gpu;
use ddi_desktop::library::noteskins::DiskSkin;
use ddi_desktop::play::skins::{Prepared, prepare, prepare_authoring};
use ddi_desktop::play::view::{Formats, View};
use ddi_noteskin::lua::Env;
use ddi_noteskin::params::Value;
use ddi_render::field_preview::{FieldPreview, ReceptorPreview};
use ddi_render::{Painter, Renderer, SkinBlending, skin_store};
use ddi_shell::stage::StagedSkin;
use ddi_ui::screens::prompt_controls::{Controls, Picture};
use ddi_ui::state::settings::Settings;

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
}

impl Rig {
    /// A device of its own, so a store of its own.
    fn new() -> Option<Rig> {
        common::indexes();
        let adapter = common::gpu::adapter_or_skip()?;
        let (device, queue) = gpu::device(&adapter).unwrap();
        Some(Rig { device, queue })
    }

    fn stats(&self) -> skin_store::Stats {
        skin_store::stats(&self.device)
    }

    fn submit(&self, encoder: wgpu::CommandEncoder) {
        self.queue.submit(Some(encoder.finish()));
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// `skin` put on `renderer`, as a play's or a preview's is.
    fn upload(
        &self,
        renderer: &mut Renderer,
        skin: Prepared,
    ) -> ddi_render::noteskin::NoteskinPlay {
        let Prepared { play, images, .. } = skin;
        renderer
            .install_noteskin(&self.device, &self.queue, Some(play), false, |r, p| {
                ddi_shell::stage::upload_noteskin(
                    r,
                    &self.device,
                    &self.queue,
                    p,
                    images.iter().map(Option::as_ref),
                );
            })
            .expect("a skin")
    }

    /// A frame of the desktop's field preview, its threads given a moment.
    fn frame(&self, field: &mut Field, painter: &mut Painter) {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        field.draw(&self.device, &self.queue, &mut encoder, painter);
        self.submit(encoder);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }

    /// The diagram of `controls` drawn at rest with the skin it wants.
    fn diagram(&self, controls: &Controls) -> Vec<u8> {
        let (options, want, layout) = ddi_shell::receptor_skin(controls);
        let skin = read(&layout, want.env(&layout));
        let mut preview = self.preview();
        self.put_on(&mut preview, skin);
        preview.set_options(options);
        preview.set_receptors(Some(ReceptorPreview {
            layout: Rc::new(layout),
            time: 0.0,
            active: None,
        }));
        self.picture(&mut preview, [256, 64])
    }

    fn preview(&self) -> FieldPreview {
        FieldPreview::new(
            &self.device,
            &self.queue,
            Some(wgpu::TextureFormat::Rgba16Float),
            &[ddi_render::HUD_FONT],
        )
    }

    fn put_on(&self, preview: &mut FieldPreview, skin: Prepared) {
        preview.set_noteskin(&self.device, &self.queue, Some(skin.play), |r, p| {
            ddi_shell::stage::upload_noteskin(
                r,
                &self.device,
                &self.queue,
                p,
                skin.images.iter().map(Option::as_ref),
            );
        });
    }

    /// `preview`'s next frame, of `size` pixels (rows of a multiple of 64).
    fn picture(&self, preview: &mut FieldPreview, size: [u32; 2]) -> Vec<u8> {
        let mut encoder = self.device.create_command_encoder(&Default::default());
        preview.draw(&self.device, &self.queue, &mut encoder, size, 0.0);
        self.submit(encoder);
        gpu::read_rgba(&self.device, &self.queue, preview.texture().expect("drawn"))
    }
}

fn read(layout: &Layout, env: Env) -> Prepared {
    let skins = ddi_desktop::library::noteskins::bundled();
    prepare(ddi_noteskin::bundled::INFINITO, layout, env, &skins).expect("Infinito reads")
}

/// A stage's skin for a play that may be given shocks: what the play
/// readies for itself.
fn stages_skin(settings: &Settings, layout: &Layout) -> Prepared {
    let song = ddi_engine::demo::song(&layout.id, 120.0).expect("a demo");
    let mut wants = ddi_shell::play_skins(settings, &song, &song.charts[0], layout, 0.0);
    ddi_shell::stage_skin_env(&mut wants.env, true);
    let (key, env) = ddi_shell::first_there(wants, &[]);
    assert_eq!(key, ddi_noteskin::bundled::INFINITO);
    read(layout, env)
}

/// The prompt's diagram of a stage that may be given shocks, warmed by
/// song select, is drawn from the copy its play then draws from.
#[test]
fn a_stages_play_adopts_its_prompts_skin() {
    let Some(rig) = Rig::new() else {
        return;
    };
    let mut painter = Painter::new(&rig.device, &rig.queue, wgpu::TextureFormat::Rgba8Unorm);
    let (settings, layout) = (Settings::default(), Layout::dance_single());
    let mut field = Field::default();
    let mut draw = |field: &mut Field| rig.frame(field, &mut painter);
    let picture = |stage| Picture {
        controls: Rc::new(Controls::new(&layout, &settings).on_stage(stage)),
        size: [320.0, 64.0],
        ready: Rc::default(),
        time: 0.0,
        active: None,
    };
    // Out of a room first, as the loader readies it.
    let alone = picture(None);
    field.set_receptors(Some(&alone));
    let mut frames = 0;
    while !alone.ready.get() {
        draw(&mut field);
        frames += 1;
        assert!(frames < common::SKIN_FRAMES, "the skin never came");
    }
    assert_eq!((rig.stats().shared, rig.stats().skins), (1, 1));
    // The stage's: the diagram there from its first frame, drawn with the
    // skin it has until the stage's is in.
    let stage = picture(Some(true));
    field.set_receptors(Some(&stage));
    draw(&mut field);
    assert!(stage.ready.get(), "the diagram on its first frame");
    let mut frames = 0;
    while !field.ready() {
        assert!(field.animating(), "frames go on while the skin is read");
        draw(&mut field);
        frames += 1;
        assert!(frames < common::SKIN_FRAMES, "the stage's skin never came");
    }
    draw(&mut field);
    let prompt = rig.stats();
    assert_eq!(
        prompt.skins, 1,
        "the stage's in place of the other: {prompt:?}"
    );
    // Then the play.
    let mut play = Renderer::new(
        &rig.device,
        &rig.queue,
        wgpu::TextureFormat::Rgba8UnormSrgb,
        SkinBlending::PlainView(wgpu::TextureFormat::Rgba8Unorm),
        &[ddi_render::HUD_FONT],
    );
    let _skin = rig.upload(&mut play, stages_skin(&settings, &layout));
    let now = rig.stats();
    assert_eq!(
        now.adopted,
        prompt.adopted + 1,
        "the play adopts it: {now:?}"
    );
    assert_eq!((now.skins, now.users, now.shared), (1, 2, prompt.shared));
}

/// A stage's diagram is the same picture as any other play's.
#[test]
fn a_stages_diagram_is_drawn_the_same() {
    let Some(rig) = Rig::new() else {
        return;
    };
    let controls = Controls::new(&Layout::dance_single(), &Settings::default());
    let alone = rig.diagram(&controls);
    assert!(alone.chunks(4).any(|p| p[3] > 0), "something is drawn");
    for shocks in [false, true] {
        let stage = rig.diagram(&controls.clone().on_stage(Some(shocks)));
        assert!(stage == alone, "shocks {shocks}");
    }
}

/// A skin drawn from atlas pages only as tall as their images need is the
/// picture drawn from square ones, value for value, and takes less.
#[test]
fn a_page_as_tall_as_its_images_need_draws_the_same() {
    let Some(rig) = Rig::new() else {
        return;
    };
    let layout = Layout::dance_single();
    let mut held = Vec::new();
    let mut pictures = Vec::new();
    for trim in [false, true] {
        // Each its own copy.
        let mut preview = rig.preview();
        preview.renderer_mut().set_page_trim(trim);
        rig.put_on(&mut preview, stages_skin(&Settings::default(), &layout));
        let mut drawn = Vec::new();
        for (size, seconds) in [
            ([256, 480], 1.0),
            ([256, 480], 3.3),
            ([704, 720], 5.1),
            ([1280, 1440], 7.4),
        ] {
            preview.seek(seconds);
            drawn.push(rig.picture(&mut preview, size));
        }
        pictures.push(drawn);
        held.push(rig.stats().bytes);
    }
    for (i, (square, trimmed)) in pictures[0].iter().zip(&pictures[1]).enumerate() {
        let apart = square.iter().zip(trimmed).filter(|(a, b)| a != b).count();
        assert_eq!(apart, 0, "picture {i}, of {} values", square.len());
    }
    assert!(held[1] < held[0], "{held:?}");
}

/// A variant of the skin a preview holds (other values given to its
/// scripts, the same images) is drawn from the textures there, the same
/// picture as from textures of its own.
#[test]
fn a_skins_next_variant_is_drawn_from_the_copy_there() {
    let Some(rig) = Rig::new() else {
        return;
    };
    let layout = Layout::dance_single();
    let (_, want, _) = ddi_shell::receptor_skin(&Controls::new(&layout, &Settings::default()));
    let env = want.env(&layout);
    assert!(!env.judgment_colors.is_empty());
    let other = || {
        let judgment_colors = Vec::new();
        read(
            &layout,
            Env {
                judgment_colors,
                ..env.clone()
            },
        )
    };
    let drawn = |preview: &mut FieldPreview| {
        preview.seek(3.3);
        rig.picture(preview, [256, 480])
    };
    let mut preview = rig.preview();
    rig.put_on(&mut preview, read(&layout, env.clone()));
    drawn(&mut preview);
    let one = rig.stats();
    assert_eq!((one.skins, one.shared, one.adopted), (1, 1, 0));
    rig.put_on(&mut preview, other());
    let picture = drawn(&mut preview);
    let now = rig.stats();
    assert_eq!((now.skins, now.users), (1, 1));
    assert_eq!((now.shared, now.adopted), (1, 1), "nothing uploaded again");
    drop(preview);
    assert_eq!(rig.stats().skins, 0);
    let mut alone = rig.preview();
    rig.put_on(&mut alone, other());
    assert!(drawn(&mut alone) == picture, "the same picture");
    assert_eq!(rig.stats().shared, 2);
}

/// A play's view given the skin it has again, whole or in steps, draws
/// from the copy there.
#[test]
fn a_plays_view_finds_its_own_copy() {
    let Some(rig) = Rig::new() else {
        return;
    };
    let (device, queue) = (&rig.device, &rig.queue);
    let formats = Formats::of(wgpu::TextureFormat::Rgba8Unorm, false);
    let mut view = View::new(device, queue, formats);
    let skin = || stages_skin(&Settings::default(), &Layout::dance_single());
    let warm = |view: &mut View| {
        while !view.warmed() {
            view.warm(device, queue, wgpu::TextureFormat::Rgba8Unorm);
        }
    };
    let whole = |view: &mut View| {
        let made = skin();
        view.set_noteskin(device, queue, Some((made.play, made.images, made.strike)));
    };
    whole(&mut view);
    warm(&mut view);
    assert_eq!((rig.stats().shared, rig.stats().adopted), (1, 0));
    whole(&mut view);
    warm(&mut view);
    assert_eq!((rig.stats().shared, rig.stats().adopted), (1, 1));
    let made = skin();
    let mut staged = StagedSkin::new(made.play, made.images, Box::new(drop));
    assert!(staged.step(&mut *view, device, queue, 1), "all in at once");
    warm(&mut view);
    let now = rig.stats();
    assert_eq!((now.shared, now.adopted), (1, 2));
    assert_eq!((now.skins, now.users), (1, 1));
}

/// Tiles of long notes, a part each, their colors apart.
const TILES: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" width="64" height="64"><defs>
  <symbol id="green" viewBox="-16 0 32 16">
    <rect id="a" data-role="shadow" x="-16" y="0" width="32" height="16" fill="#20c040"/>
  </symbol>
  <symbol id="red" viewBox="-16 0 32 16">
    <rect id="b" data-role="shadow" x="-16" y="0" width="32" height="16" fill="#ff2040"/>
  </symbol>
  <symbol id="blue" viewBox="-16 0 32 16">
    <rect id="c" data-role="shadow" x="-12" y="0" width="24" height="16" fill="#2040ff"/>
  </symbol>
</defs></svg>"##;

/// Holds of a green body between a red head and a blue cap; rolls of a
/// green body too, or a blue one, as the skin's parameter says.
const TILED: &str = r##"local ret = ... or {}
local oldRedir, oldLoad = ret.Redir, ret.Load
local function body(kind) return "^" .. kind .. " body" end
ret.Redir = function(button, element)
    local e = string.lower(element)
    if string.find(e, body("hold")) or string.find(e, body("roll")) then
        return button, element
    end
    return oldRedir(button, element)
end
ret.Load = function()
    local e = string.lower(Var "Element")
    if string.find(e, body("hold")) then
        return Def.LongNote {File = "tiles.svg", Head = "red", Body = "green", Cap = "blue"}
    end
    if string.find(e, body("roll")) then
        local tile = NOTESKIN:GetParameter("BlueRolls") and "blue" or "green"
        return Def.LongNote {File = "tiles.svg", Body = tile}
    end
    return oldLoad()
end
return ret
"##;

/// A load of a skin whose long notes repeat an image another load of the same
/// images only draws whole, so packed, uploads its own: drawn from the
/// other's page, they would repeat every image of it.
#[test]
fn an_image_a_load_repeats_is_not_drawn_from_anothers_page() {
    let Some(rig) = Rig::new() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("ddi-tiled-skin-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let metrics = "[Global]\nFallbackNoteSkin=Peters-DDR\n\n[Parameters]\nList=BlueRolls\n\n\
                   [Parameter BlueRolls]\nType=Toggle\nDefault=0\n";
    for (name, text) in [
        ("tiles.svg", TILES),
        ("NoteSkin.lua", TILED),
        ("metrics.ini", metrics),
    ] {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let tiled = DiskSkin {
        game: "dance".into(),
        name: "Tiled".into(),
        dir: dir.clone(),
        bundled: false,
        variant_of: None,
    };
    let key = tiled.key();
    let mut skins = vec![tiled];
    skins.extend(ddi_desktop::library::noteskins::bundled());
    let load = |blue: bool| {
        let params = [("BlueRolls".to_string(), Value::Bool(blue))].into();
        let env = Env {
            params,
            ..Env::default()
        };
        let made = prepare_authoring(&key, &Layout::dance_single(), env, &skins).expect("it loads");
        assert_eq!(
            (made.load_error.as_ref(), &made.play.notes),
            (None, &vec![])
        );
        made
    };
    let drawn = |preview: &mut FieldPreview| {
        let at = [2.0, 3.3, 5.1, 7.4];
        at.map(|seconds| {
            preview.seek(seconds);
            rig.picture(preview, [256, 480])
        })
    };
    let mut preview = rig.preview();
    rig.put_on(&mut preview, load(false));
    let first = drawn(&mut preview);
    rig.put_on(&mut preview, load(true));
    let after = drawn(&mut preview);
    drop(preview);
    assert_eq!(rig.stats().skins, 0);
    let mut alone = rig.preview();
    rig.put_on(&mut alone, load(true));
    let own = drawn(&mut alone);
    assert!(first != own, "the rolls are another color");
    for (i, (after, own)) in after.iter().zip(&own).enumerate() {
        let apart = after.iter().zip(own).filter(|(a, b)| a != b).count();
        assert_eq!(apart, 0, "picture {i}, of {} values", own.len());
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The skin a field preview readies ahead (the start menu's, song
/// select's) is shared once it is in, though no frame has drawn it.
#[test]
fn a_skin_readied_ahead_is_found_before_any_frame_draws_it() {
    let Some(rig) = Rig::new() else {
        return;
    };
    let mut painter = Painter::new(&rig.device, &rig.queue, wgpu::TextureFormat::Rgba8Unorm);
    let controls = Controls::new(&Layout::dance_single(), &Settings::default());
    let mut field = Field::default();
    field.warm(&controls);
    let mut frames = 0;
    while !field.ready() {
        rig.frame(&mut field, &mut painter);
        frames += 1;
        assert!(frames < common::SKIN_FRAMES, "the skin never came");
    }
    assert_eq!(field.frames(), 0, "nothing drawn");
    let (_, want, layout) = ddi_shell::receptor_skin(&controls);
    let mut preview = rig.preview();
    rig.put_on(&mut preview, read(&layout, want.env(&layout)));
    let now = rig.stats();
    assert_eq!((now.skins, now.users), (1, 2));
    assert_eq!((now.shared, now.adopted), (1, 1));
}
