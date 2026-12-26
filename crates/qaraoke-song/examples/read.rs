//! Prints what is read from a song, to check the readers against real files.
//!
//! `cargo run -p qaraoke-song --example read -- song.kar`

use std::{error::Error, path::Path};

use qaraoke_song::SongFiles;

fn main() -> Result<(), Box<dyn Error>> {
    let Some(path) = std::env::args_os().nth(1) else {
        return Err("give a .kar or .mid file".into());
    };
    let song = SongFiles::find(Path::new(&path))?.read(None)?;
    println!("Title:    {}", song.title);
    println!("Artist:   {}", song.artist.as_deref().unwrap_or("-"));
    println!("Code:     {}", song.code.as_deref().unwrap_or("-"));
    println!("Encoding: {:?}", song.encoding);
    println!("Length:   {:.2}", song.music.duration().as_secs_f64());
    for line in &song.lyrics {
        let [start, end] = [line.first_start(), line.last_start()].map(|t| t.as_secs_f64());
        println!("{start:8.2} to {end:7.2}  {}", line.text());
    }
    Ok(())
}
