//! Print a chart estimate as JSON using the same text decoder as library imports.
use std::{env, fs, path::PathBuf};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    const USAGE: &str = "usage: estimate [--song-select] FILE INDEX";
    let mut args = env::args_os().skip(1).peekable();
    let song_select = args.next_if(|arg| arg == "--song-select").is_some();
    let path = PathBuf::from(args.next().ok_or(USAGE)?);
    let index = args
        .next()
        .and_then(|x| x.into_string().ok())
        .ok_or("expected zero-based chart index")?
        .parse()?;
    if args.next().is_some() {
        return Err(USAGE.into());
    }
    let song = ddi_chart::formats::sm::parse_simfile(
        &ddi_library::pack::decode_text(&fs::read(&path)?),
        path.extension()
            .and_then(|e| e.to_str())
            .ok_or("missing file extension")?,
    )?;
    let estimate = if song_select {
        ddi_rating::estimate_for_song_select(&song, index)?
    } else {
        ddi_rating::estimate(&song, index)?
    };
    println!("{}", serde_json::to_string(&estimate)?);
    Ok(())
}
