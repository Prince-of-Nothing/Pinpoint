//! Builds contour lines (GeoJSON) from elevation tiles.
//!
//! Usage:
//!   pinpoint-contours --out <dir> [--interval 10] [--index 50] [--simplify-m 5] <tile.tif>...
//!
//! Each tile becomes `<dir>/<tile name>.geojson`. The tiles are read from the
//! paths given; nothing is downloaded. Keep the tiles and the output under
//! `data/`, which is ignored by git.

use pinpoint_desktop::{contours, dem};
use std::path::PathBuf;

const USAGE: &str = "usage: pinpoint-contours --out <dir> [--interval M] [--index M] \
[--simplify-m M] <tile.tif>...";
/// A tile larger than this is refused before it is read into memory.
const MAX_TILE_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Debug, PartialEq)]
struct Options {
    out: PathBuf,
    interval_m: f64,
    index_m: f64,
    simplify_m: f64,
    tiles: Vec<PathBuf>,
}

fn parse_metres(flag: &str, raw: Option<String>) -> Result<f64, String> {
    let raw = raw.ok_or_else(|| format!("{flag} needs a value"))?;
    let value: f64 = raw
        .parse()
        .map_err(|_| format!("{flag} must be a number of metres, got {raw:?}"))?;
    if !(value.is_finite() && value >= 0.0) {
        return Err(format!("{flag} must be zero or more, got {raw:?}"));
    }
    Ok(value)
}

fn parse_args(args: impl Iterator<Item = String>) -> Result<Options, String> {
    let mut out: Option<PathBuf> = None;
    let mut interval_m = 10.0;
    let mut index_m = 50.0;
    let mut simplify_m = 5.0;
    let mut tiles = Vec::new();
    let mut args = args;
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--out" => out = Some(PathBuf::from(args.next().ok_or("--out needs a folder")?)),
            "--interval" => {
                interval_m = parse_metres("--interval", args.next())?;
                if interval_m <= 0.0 {
                    return Err("--interval must be above zero".to_string());
                }
            }
            "--index" => index_m = parse_metres("--index", args.next())?,
            "--simplify-m" => simplify_m = parse_metres("--simplify-m", args.next())?,
            flag if flag.starts_with("--") => return Err(format!("unknown option {flag}")),
            _ => tiles.push(PathBuf::from(arg)),
        }
    }
    let out = out.ok_or("--out is required")?;
    if tiles.is_empty() {
        return Err("give at least one tile to read".to_string());
    }
    Ok(Options {
        out,
        interval_m,
        index_m,
        simplify_m,
        tiles,
    })
}

fn run(options: &Options) -> Result<(), String> {
    std::fs::create_dir_all(&options.out)
        .map_err(|e| format!("cannot create {}: {e}", options.out.display()))?;
    for tile in &options.tiles {
        let size = std::fs::metadata(tile)
            .map_err(|e| format!("{}: {e}", tile.display()))?
            .len();
        if size > MAX_TILE_BYTES {
            return Err(format!("{} is larger than 512 MB", tile.display()));
        }
        let bytes = std::fs::read(tile).map_err(|e| format!("{}: {e}", tile.display()))?;
        let grid = dem::read_geotiff(&bytes).map_err(|e| format!("{}: {e}", tile.display()))?;
        let lines = contours::contours(&grid, options.interval_m);
        let lines =
            contours::simplify_lines(lines, options.simplify_m / contours::METRES_PER_DEGREE);
        let geojson = contours::to_geojson(&lines, options.index_m);
        let stem = tile
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_else(|| "tile".to_string());
        let target = options.out.join(format!("{stem}.geojson"));
        std::fs::write(&target, &geojson).map_err(|e| format!("{}: {e}", target.display()))?;
        println!(
            "{}: {} lines, {} bytes -> {}",
            tile.display(),
            lines.len(),
            geojson.len(),
            target.display()
        );
    }
    Ok(())
}

fn main() {
    let options = match parse_args(std::env::args().skip(1)) {
        Ok(options) => options,
        Err(message) => {
            eprintln!("pinpoint-contours: {message}\n{USAGE}");
            std::process::exit(2);
        }
    };
    if let Err(message) = run(&options) {
        eprintln!("pinpoint-contours: {message}");
        std::process::exit(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(list: &[&str]) -> std::vec::IntoIter<String> {
        list.iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn defaults_are_ten_metre_lines_with_index_every_fifty() {
        let options = parse_args(args(&["--out", "data/contours", "a.tif", "b.tif"])).unwrap();
        assert_eq!(options.interval_m, 10.0);
        assert_eq!(options.index_m, 50.0);
        assert_eq!(options.simplify_m, 5.0);
        assert_eq!(
            options.tiles,
            vec![PathBuf::from("a.tif"), PathBuf::from("b.tif")]
        );
    }

    #[test]
    fn refuses_missing_inputs_and_bad_numbers() {
        assert!(parse_args(args(&["a.tif"])).is_err(), "--out is required");
        assert!(
            parse_args(args(&["--out", "d"])).is_err(),
            "a tile is required"
        );
        assert!(parse_args(args(&["--out", "d", "--interval", "0", "a.tif"])).is_err());
        assert!(parse_args(args(&["--out", "d", "--index", "many", "a.tif"])).is_err());
        assert!(parse_args(args(&["--out", "d", "--bogus", "a.tif"])).is_err());
    }
}
