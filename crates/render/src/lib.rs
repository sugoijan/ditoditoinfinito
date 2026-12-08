//! wgpu renderer for the gameplay scene and the 2D pass.
//!
//! Draws an `engine::Frame` with instanced procedural quads (`sprite`) and
//! glyphon text (`text`), and a screen's draw list (`draw2d`) with the
//! `painter`, its textures cached by source (`texture_cache`) and its
//! text runs on atlas pages (`text_atlas`). Receives a `wgpu::Device`,
//! `Queue` and target view from the platform shell; never touches web-sys
//! or winit, so it runs unchanged on web and desktop.
//!
//! See `docs/PLAN.md` §3.4 and `docs/plans/ui-core.md`.

pub mod actors2d;
pub mod art;
pub mod atlas;
pub mod background;
mod batching;
pub mod character;
pub mod color;
pub mod cosmic;
pub mod draw2d;
pub mod editor_audio;
pub mod editor_field;
pub mod field_preview;
mod gaussian;
pub mod generative;
pub mod gpu;
mod hud;
pub use hud::{BattleBar, HudSpots};
mod instances;
pub mod lyrics;
pub mod material;
mod mipmaps;
pub mod model;
pub mod movie_picture;
pub mod note_colors;
pub mod noteskin;
mod offscreen;
pub mod painter;
pub mod renderer;
pub mod scene;
mod score_count;
pub mod script_movies;
pub mod scripted;
pub mod skin_store;
pub mod sprite;
pub mod stage;
pub mod stencil;
pub mod text;
pub mod text_atlas;
pub mod texture_cache;
pub mod textured;

pub use background::{BLACK, Backdrop, BackgroundPipeline, PLAIN};
pub use draw2d::{Affine, Blend, Command, DrawList, Quad, TextRun};
pub use gpu::write_rgba;
pub use painter::{Painter, PainterStats};
pub use renderer::{FrameStats, Renderer, SkinBlending};
pub use scene::{ColorScheme, FieldGeometry, Preview, RenderOptions, ScoreDelta, Skin, field_span};
pub use sprite::{GLYPH_QUAD, Glyph, Instance, Paint, Shape, SpritePipeline};
pub use text::{Align, TextItem, TextPipeline};
pub use text_atlas::RunRasterizer;
pub use texture_cache::{TextureId, TextureKey};

/// The bundled HUD font used by game field previews and authoring hosts.
pub const HUD_FONT: &[u8] =
    include_bytes!("../../../assets/fonts/IosevkaCustom-ExtraBold-latin.ttf");
