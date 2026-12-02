//! Reads an elevation tile (a GeoTIFF such as one Copernicus GLO-30 tile) into
//! the regular grid that `contours` works on.
//!
//! The georeference comes from the two GeoTIFF tags every tile carries: the
//! pixel scale (degrees per pixel) and the tiepoint that places one pixel on the
//! map. Only single-band float or 16-bit integer rasters are accepted; anything
//! else is refused rather than guessed at.

use crate::contours::{Grid, GridError};
use std::io::Cursor;
use tiff::decoder::{Decoder, DecodingResult};
use tiff::tags::Tag;

/// Why a tile cannot be read.
#[derive(Debug, Clone, PartialEq)]
pub enum DemError {
    /// The file is not a TIFF, or the TIFF is damaged.
    Tiff(String),
    /// The raster's sample type is not one this reader handles.
    Unsupported(String),
    /// The file has no pixel-scale or tiepoint tag, so its position is unknown.
    NotGeoreferenced,
    /// The raster does not form a valid grid.
    Grid(GridError),
}

impl std::fmt::Display for DemError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Tiff(detail) => write!(f, "the file is not a readable TIFF: {detail}"),
            Self::Unsupported(kind) => {
                write!(f, "the elevation raster is {kind}, which is not supported")
            }
            Self::NotGeoreferenced => write!(f, "the TIFF has no georeference tags"),
            Self::Grid(error) => write!(f, "the elevation raster is not a valid grid: {error}"),
        }
    }
}

/// Reads a single-band GeoTIFF from memory into a [`Grid`]. The raster's first
/// pixel is the north-west corner, so the grid is north-up with a negative
/// latitude step.
pub fn read_geotiff(bytes: &[u8]) -> Result<Grid, DemError> {
    let mut decoder =
        Decoder::new(Cursor::new(bytes)).map_err(|e| DemError::Tiff(e.to_string()))?;
    let (width, height) = decoder
        .dimensions()
        .map_err(|e| DemError::Tiff(e.to_string()))?;
    let scale = decoder
        .get_tag_f64_vec(Tag::ModelPixelScaleTag)
        .map_err(|_| DemError::NotGeoreferenced)?;
    let tie = decoder
        .get_tag_f64_vec(Tag::ModelTiepointTag)
        .map_err(|_| DemError::NotGeoreferenced)?;
    if scale.len() < 2 || tie.len() < 6 {
        return Err(DemError::NotGeoreferenced);
    }
    let values: Vec<f32> = match decoder
        .read_image()
        .map_err(|e| DemError::Tiff(e.to_string()))?
    {
        DecodingResult::F32(values) => values,
        DecodingResult::I16(values) => values.into_iter().map(f32::from).collect(),
        other => {
            return Err(DemError::Unsupported(format!("{:?}", sample_kind(&other))));
        }
    };
    // The tiepoint maps raster pixel (tie_i, tie_j) to (x, y). Pixel (0, 0) is
    // then at x - tie_i * sx, and y rises as the row index falls.
    let (sx, sy) = (scale[0], scale[1]);
    let origin_lon = tie[3] - tie[0] * sx;
    let origin_lat = tie[4] + tie[1] * sy;
    Grid::new(
        width as usize,
        height as usize,
        (origin_lon, origin_lat),
        (sx, -sy),
        values,
    )
    .map_err(DemError::Grid)
}

fn sample_kind(result: &DecodingResult) -> &'static str {
    match result {
        DecodingResult::U8(_) => "8-bit unsigned",
        DecodingResult::U16(_) => "16-bit unsigned",
        DecodingResult::U32(_) => "32-bit unsigned",
        DecodingResult::U64(_) => "64-bit unsigned",
        DecodingResult::I8(_) => "8-bit signed",
        DecodingResult::I16(_) => "16-bit signed",
        DecodingResult::I32(_) => "32-bit signed",
        DecodingResult::I64(_) => "64-bit signed",
        DecodingResult::F32(_) => "32-bit float",
        DecodingResult::F64(_) => "64-bit float",
        _ => "of an unknown sample type",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiff::encoder::{colortype::Gray32Float, TiffEncoder};

    /// Writes a 4 by 3 float raster with a 0.25 by 0.5 degree pixel, its
    /// north-west corner at 28 E, 47 N.
    fn tile_bytes(values: &[f32], tie: [f64; 6]) -> Vec<u8> {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut encoder = TiffEncoder::new(&mut cursor).expect("encoder");
            let mut image = encoder.new_image::<Gray32Float>(4, 3).expect("image");
            image
                .encoder()
                .write_tag(Tag::ModelPixelScaleTag, &[0.25f64, 0.5, 0.0][..])
                .expect("scale tag");
            image
                .encoder()
                .write_tag(Tag::ModelTiepointTag, &tie[..])
                .expect("tiepoint tag");
            image.write_data(values).expect("pixels");
        }
        cursor.into_inner()
    }

    #[test]
    fn reads_values_and_georeference_from_a_geotiff() {
        let values: Vec<f32> = (0..12).map(|v| v as f32 * 10.0).collect();
        let bytes = tile_bytes(&values, [0.0, 0.0, 0.0, 28.0, 47.0, 0.0]);
        let grid = read_geotiff(&bytes).expect("reads");
        assert_eq!((grid.width, grid.height), (4, 3));
        assert_eq!(grid.values, values);
        assert_eq!((grid.origin_lon, grid.origin_lat), (28.0, 47.0));
        assert_eq!((grid.step_lon, grid.step_lat), (0.25, -0.5));
        // The second row starts half a degree further south.
        assert_eq!(grid.origin_lat + grid.step_lat, 46.5);
    }

    #[test]
    fn a_tiepoint_away_from_the_corner_moves_the_origin() {
        let values = vec![1.0f32; 12];
        // Pixel (2, 1) sits at 28.5 E, 46.5 N, so pixel (0, 0) is 0.5 W and 0.5 N of that.
        let bytes = tile_bytes(&values, [2.0, 1.0, 0.0, 28.5, 46.5, 0.0]);
        let grid = read_geotiff(&bytes).expect("reads");
        assert_eq!(grid.origin_lon, 28.0);
        assert_eq!(grid.origin_lat, 47.0);
    }

    #[test]
    fn refuses_a_file_that_is_not_a_tiff() {
        assert!(matches!(
            read_geotiff(b"not a tiff file"),
            Err(DemError::Tiff(_))
        ));
    }

    #[test]
    fn refuses_a_tiff_without_georeference() {
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut encoder = TiffEncoder::new(&mut cursor).expect("encoder");
            let image = encoder.new_image::<Gray32Float>(2, 2).expect("image");
            image.write_data(&[1.0f32, 2.0, 3.0, 4.0]).expect("pixels");
        }
        assert_eq!(
            read_geotiff(&cursor.into_inner()),
            Err(DemError::NotGeoreferenced)
        );
    }

    /// The builder's path end to end: a georeferenced tile in, GeoJSON out.
    /// The tile is a cone whose contour rings are known, so the output can be
    /// checked against it.
    #[test]
    fn a_cone_tile_becomes_geojson_with_its_rings() {
        let (width, height) = (31usize, 31usize);
        let centre = 15.0_f64;
        let mut values = Vec::with_capacity(width * height);
        for j in 0..height {
            for i in 0..width {
                let r = ((i as f64 - centre).powi(2) + (j as f64 - centre).powi(2)).sqrt();
                values.push((50.5 - r) as f32);
            }
        }
        let mut cursor = Cursor::new(Vec::new());
        {
            let mut encoder = TiffEncoder::new(&mut cursor).expect("encoder");
            let mut image = encoder
                .new_image::<Gray32Float>(width as u32, height as u32)
                .expect("image");
            image
                .encoder()
                .write_tag(Tag::ModelPixelScaleTag, &[0.01f64, 0.01, 0.0][..])
                .expect("scale tag");
            image
                .encoder()
                .write_tag(
                    Tag::ModelTiepointTag,
                    &[0.0f64, 0.0, 0.0, 28.0, 47.3, 0.0][..],
                )
                .expect("tiepoint tag");
            image.write_data(&values).expect("pixels");
        }
        let grid = read_geotiff(&cursor.into_inner()).expect("reads");
        let lines = crate::contours::contours(&grid, 5.0);
        let lines = crate::contours::simplify_lines(lines, 1e-5);
        let geojson = crate::contours::to_geojson(&lines, 50.0);
        let value: serde_json::Value = serde_json::from_str(&geojson).expect("valid JSON");
        let features = value["features"].as_array().expect("features");
        let inner: Vec<&serde_json::Value> = features
            .iter()
            .filter(|f| matches!(f["properties"]["ele"].as_i64(), Some(40 | 45 | 50)))
            .collect();
        assert_eq!(inner.len(), 3, "one feature per inner ring");
        for feature in inner {
            let coords = feature["geometry"]["coordinates"]
                .as_array()
                .expect("coords");
            let first = &coords[0];
            let last = &coords[coords.len() - 1];
            assert_eq!(first, last, "the ring is closed in the output");
        }
    }
}
