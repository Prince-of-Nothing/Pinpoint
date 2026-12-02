//! Contour lines from an elevation grid, for the optional contour pack.
//!
//! Pure Rust and dependency-free: marching squares over a regular grid, the
//! segments joined into lines through shared cell edges, thinned with
//! Ramer-Douglas-Peucker to keep the pack small, and written as GeoJSON. A cell
//! with any nodata corner is skipped, so no line crosses missing data.
//!
//! Nodata is the GLO-30 convention for a missing sample: a non-finite value or
//! one below [`NODATA_BELOW_M`]. Real land is never that low.

use std::collections::{HashMap, VecDeque};
use std::fmt::Write as _;

/// Elevations below this are nodata (see the module note).
pub const NODATA_BELOW_M: f32 = -1000.0;
/// Most contour levels one grid may produce. A guard against a bad interval.
pub const MAX_LEVELS: usize = 10_000;
/// Metres per degree of latitude, used to turn metres into a thinning tolerance.
pub const METRES_PER_DEGREE: f64 = 111_320.0;

/// Why a grid cannot be built.
#[derive(Debug, Clone, PartialEq)]
pub enum GridError {
    /// Fewer than two nodes in one direction, so there are no cells.
    TooSmall,
    /// The value count is not `width * height`.
    LengthMismatch { expected: usize, actual: usize },
    /// A step is zero or not a finite number.
    BadStep,
}

impl std::fmt::Display for GridError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::TooSmall => write!(f, "the elevation grid needs at least 2 by 2 nodes"),
            Self::LengthMismatch { expected, actual } => {
                write!(f, "the grid holds {actual} values, expected {expected}")
            }
            Self::BadStep => write!(f, "the grid step must be a finite, non-zero number"),
        }
    }
}

/// A regular elevation grid. Values are row-major (`j` is the row, `i` the
/// column) and in metres. Node `(i, j)` sits at
/// `(origin_lon + i * step_lon, origin_lat + j * step_lat)`.
#[derive(Debug, Clone, PartialEq)]
pub struct Grid {
    pub width: usize,
    pub height: usize,
    pub origin_lon: f64,
    pub origin_lat: f64,
    pub step_lon: f64,
    /// Negative for north-up rasters, where the rows run south.
    pub step_lat: f64,
    pub values: Vec<f32>,
}

impl Grid {
    pub fn new(
        width: usize,
        height: usize,
        origin: (f64, f64),
        step: (f64, f64),
        values: Vec<f32>,
    ) -> Result<Self, GridError> {
        if width < 2 || height < 2 {
            return Err(GridError::TooSmall);
        }
        let expected = width * height;
        if values.len() != expected {
            return Err(GridError::LengthMismatch {
                expected,
                actual: values.len(),
            });
        }
        let (step_lon, step_lat) = step;
        if !(step_lon.is_finite() && step_lat.is_finite() && step_lon != 0.0 && step_lat != 0.0) {
            return Err(GridError::BadStep);
        }
        Ok(Self {
            width,
            height,
            origin_lon: origin.0,
            origin_lat: origin.1,
            step_lon,
            step_lat,
            values,
        })
    }

    fn value(&self, i: usize, j: usize) -> f32 {
        self.values[j * self.width + i]
    }

    fn valid(&self, i: usize, j: usize) -> bool {
        let v = self.value(i, j);
        v.is_finite() && v >= NODATA_BELOW_M
    }

    fn lon(&self, i: usize) -> f64 {
        self.origin_lon + i as f64 * self.step_lon
    }

    fn lat(&self, j: usize) -> f64 {
        self.origin_lat + j as f64 * self.step_lat
    }

    /// Lowest and highest valid elevation, or `None` when every node is nodata.
    fn valid_range(&self) -> Option<(f64, f64)> {
        let mut range: Option<(f64, f64)> = None;
        for j in 0..self.height {
            for i in 0..self.width {
                if !self.valid(i, j) {
                    continue;
                }
                let v = f64::from(self.value(i, j));
                range = Some(match range {
                    None => (v, v),
                    Some((lo, hi)) => (lo.min(v), hi.max(v)),
                });
            }
        }
        range
    }
}

/// One contour line at a single elevation.
#[derive(Debug, Clone, PartialEq)]
pub struct ContourLine {
    pub level_m: f64,
    /// `(longitude, latitude)` vertices. A closed line repeats its first point last.
    pub points: Vec<(f64, f64)>,
}

/// Elevations that are multiples of `interval_m` within `[min_m, max_m]`, in
/// order. Empty for a bad interval or a reversed range.
pub fn levels(min_m: f64, max_m: f64, interval_m: f64) -> Vec<f64> {
    if !(interval_m.is_finite() && interval_m > 0.0) || !(min_m.is_finite() && max_m.is_finite()) {
        return Vec::new();
    }
    if max_m < min_m {
        return Vec::new();
    }
    let first = (min_m / interval_m).ceil() as i64;
    let last = (max_m / interval_m).floor() as i64;
    (first..=last)
        .take(MAX_LEVELS)
        .map(|k| k as f64 * interval_m)
        .collect()
}

/// Contour lines for every `interval_m` level in the grid.
pub fn contours(grid: &Grid, interval_m: f64) -> Vec<ContourLine> {
    let Some((min, max)) = grid.valid_range() else {
        return Vec::new();
    };
    levels(min, max, interval_m)
        .into_iter()
        .flat_map(|level| contour_level(grid, level))
        .collect()
}

/// A crossing segment between two grid edges. Edges are identified by a number
/// that is the same for both cells that share them, so lines can be joined.
struct Segment {
    ea: usize,
    eb: usize,
    pa: (f64, f64),
    pb: (f64, f64),
}

/// Which cell edges a case connects, as pairs of edge indices. The edges are
/// 0 bottom, 1 right, 2 top and 3 left. Corners are a (bottom-left), b
/// (bottom-right), c (top-right) and d (top-left); a bit is set when that corner
/// is above the level. The two saddle cases (5 and 10) depend on the centre.
fn cell_pairs(case: u8, centre_above: bool) -> &'static [(usize, usize)] {
    match case {
        1 | 14 => &[(3, 0)],
        2 | 13 => &[(0, 1)],
        3 => &[(3, 1)],
        4 | 11 => &[(1, 2)],
        5 => {
            if centre_above {
                &[(0, 1), (2, 3)]
            } else {
                &[(3, 0), (1, 2)]
            }
        }
        6 | 9 => &[(0, 2)],
        7 | 8 => &[(2, 3)],
        10 => {
            if centre_above {
                &[(3, 0), (1, 2)]
            } else {
                &[(0, 1), (2, 3)]
            }
        }
        12 => &[(1, 3)],
        _ => &[],
    }
}

fn contour_level(grid: &Grid, level: f64) -> Vec<ContourLine> {
    let level32 = level as f32;
    let horizontal_edges = (grid.width - 1) * grid.height;
    // Edge numbers: horizontal edge (i, j) joins nodes (i, j) and (i + 1, j);
    // vertical edge (i, j) joins nodes (i, j) and (i, j + 1).
    let edge_h = |i: usize, j: usize| j * (grid.width - 1) + i;
    let edge_v = |i: usize, j: usize| horizontal_edges + j * grid.width + i;

    let mut segments: Vec<Segment> = Vec::new();
    for j in 0..grid.height - 1 {
        for i in 0..grid.width - 1 {
            let nodes = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            if !nodes.iter().all(|&(x, y)| grid.valid(x, y)) {
                continue;
            }
            let values: [f32; 4] = nodes.map(|(x, y)| grid.value(x, y));
            let mut case = 0u8;
            for (bit, v) in values.iter().enumerate() {
                if *v > level32 {
                    case |= 1 << bit;
                }
            }
            if case == 0 || case == 15 {
                continue;
            }
            let edge_ids = [
                edge_h(i, j),
                edge_v(i + 1, j),
                edge_h(i, j + 1),
                edge_v(i, j),
            ];
            // Each edge is written with its lower-numbered node first, so a
            // shared edge is interpolated identically from both cells.
            let edge_corners = [(0, 1), (1, 2), (3, 2), (0, 3)];
            let edge_point = |k: usize| -> (f64, f64) {
                let (p, q) = edge_corners[k];
                let (pi, pj) = nodes[p];
                let (qi, qj) = nodes[q];
                let (vp, vq) = (f64::from(values[p]), f64::from(values[q]));
                let t = (level - vp) / (vq - vp);
                (
                    grid.lon(pi) + t * (grid.lon(qi) - grid.lon(pi)),
                    grid.lat(pj) + t * (grid.lat(qj) - grid.lat(pj)),
                )
            };
            let centre = f64::from(values.iter().sum::<f32>()) / 4.0;
            for &(ea, eb) in cell_pairs(case, centre > level) {
                segments.push(Segment {
                    ea: edge_ids[ea],
                    eb: edge_ids[eb],
                    pa: edge_point(ea),
                    pb: edge_point(eb),
                });
            }
        }
    }
    join(segments, level)
}

/// Walks segments that share edges into lines. A line that comes back to its
/// starting edge is closed, and its last point is the first point again.
fn join(segments: Vec<Segment>, level: f64) -> Vec<ContourLine> {
    let mut by_edge: HashMap<usize, Vec<usize>> = HashMap::new();
    for (k, s) in segments.iter().enumerate() {
        by_edge.entry(s.ea).or_default().push(k);
        by_edge.entry(s.eb).or_default().push(k);
    }
    let mut used = vec![false; segments.len()];
    let mut lines = Vec::new();
    for start in 0..segments.len() {
        if used[start] {
            continue;
        }
        used[start] = true;
        let s = &segments[start];
        let mut chain: VecDeque<(usize, (f64, f64))> = VecDeque::from([(s.ea, s.pa), (s.eb, s.pb)]);
        extend(&mut chain, &segments, &by_edge, &mut used, true);
        extend(&mut chain, &segments, &by_edge, &mut used, false);
        lines.push(ContourLine {
            level_m: level,
            points: chain.into_iter().map(|(_, p)| p).collect(),
        });
    }
    lines
}

fn extend(
    chain: &mut VecDeque<(usize, (f64, f64))>,
    segments: &[Segment],
    by_edge: &HashMap<usize, Vec<usize>>,
    used: &mut [bool],
    at_back: bool,
) {
    loop {
        let end = if at_back { chain.back() } else { chain.front() };
        let Some(&(edge, _)) = end else {
            return;
        };
        // When a ring comes back to its first edge, both of that edge's
        // segments are already used, so the walk stops there. The point it
        // stops on is on the first edge, so the line ends where it began.
        let next = by_edge
            .get(&edge)
            .and_then(|list| list.iter().copied().find(|&k| !used[k]));
        let Some(next) = next else {
            return;
        };
        used[next] = true;
        let s = &segments[next];
        let (other, point) = if s.ea == edge {
            (s.eb, s.pb)
        } else {
            (s.ea, s.pa)
        };
        if at_back {
            chain.push_back((other, point));
        } else {
            chain.push_front((other, point));
        }
    }
}

/// Thins a line with Ramer-Douglas-Peucker. `tolerance_deg` is in degrees of
/// latitude; longitude is scaled by the cosine of the line's latitude so the
/// tolerance is roughly the same distance east and north.
pub fn simplify(points: &[(f64, f64)], tolerance_deg: f64) -> Vec<(f64, f64)> {
    if points.len() < 3 || !(tolerance_deg.is_finite() && tolerance_deg > 0.0) {
        return points.to_vec();
    }
    let lon_scale = points[0].1.to_radians().cos();
    let scaled: Vec<(f64, f64)> = points.iter().map(|&(x, y)| (x * lon_scale, y)).collect();
    let last = points.len() - 1;
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[last] = true;
    let mut stack = vec![(0usize, last)];
    while let Some((a, b)) = stack.pop() {
        let mut furthest: Option<usize> = None;
        let mut furthest_d = tolerance_deg;
        for k in a + 1..b {
            let d = distance_to_segment(scaled[k], scaled[a], scaled[b]);
            if d > furthest_d {
                furthest_d = d;
                furthest = Some(k);
            }
        }
        if let Some(k) = furthest {
            keep[k] = true;
            stack.push((a, k));
            stack.push((k, b));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter(|(_, k)| *k)
        .map(|(p, _)| *p)
        .collect()
}

fn distance_to_segment(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 == 0.0 {
        0.0
    } else {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
    };
    let (qx, qy) = (a.0 + t * dx - p.0, a.1 + t * dy - p.1);
    (qx * qx + qy * qy).sqrt()
}

/// Thins every line in place.
pub fn simplify_lines(lines: Vec<ContourLine>, tolerance_deg: f64) -> Vec<ContourLine> {
    lines
        .into_iter()
        .map(|line| ContourLine {
            level_m: line.level_m,
            points: simplify(&line.points, tolerance_deg),
        })
        .collect()
}

/// GeoJSON `FeatureCollection`. Each line carries its elevation as `ele` and
/// whether it is an index contour (a multiple of `index_every_m`) as `index`.
pub fn to_geojson(lines: &[ContourLine], index_every_m: f64) -> String {
    let mut out = String::from("{\"type\":\"FeatureCollection\",\"features\":[");
    for (n, line) in lines.iter().enumerate() {
        if n > 0 {
            out.push(',');
        }
        let ele = line.level_m.round() as i64;
        let index = index_every_m > 0.0
            && ((line.level_m / index_every_m).round() * index_every_m - line.level_m).abs() < 1e-6;
        let _ = write!(
            out,
            "{{\"type\":\"Feature\",\"properties\":{{\"ele\":{ele},\"index\":{index}}},\"geometry\":{{\"type\":\"LineString\",\"coordinates\":["
        );
        for (k, (lon, lat)) in line.points.iter().enumerate() {
            if k > 0 {
                out.push(',');
            }
            let _ = write!(out, "[{lon:.6},{lat:.6}]");
        }
        out.push_str("]}}");
    }
    out.push_str("]}");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A grid of unit steps, so node coordinates equal their indices.
    fn unit_grid(width: usize, height: usize, value: impl Fn(usize, usize) -> f32) -> Grid {
        let mut values = Vec::with_capacity(width * height);
        for j in 0..height {
            for i in 0..width {
                values.push(value(i, j));
            }
        }
        Grid::new(width, height, (0.0, 0.0), (1.0, 1.0), values).expect("grid")
    }

    #[test]
    fn grid_rejects_bad_shapes_and_steps() {
        assert_eq!(
            Grid::new(1, 3, (0.0, 0.0), (1.0, 1.0), vec![0.0; 3]),
            Err(GridError::TooSmall)
        );
        assert_eq!(
            Grid::new(2, 2, (0.0, 0.0), (1.0, 1.0), vec![0.0; 3]),
            Err(GridError::LengthMismatch {
                expected: 4,
                actual: 3
            })
        );
        assert_eq!(
            Grid::new(2, 2, (0.0, 0.0), (0.0, 1.0), vec![0.0; 4]),
            Err(GridError::BadStep)
        );
    }

    #[test]
    fn levels_are_the_multiples_inside_the_range() {
        assert_eq!(levels(12.0, 47.0, 10.0), vec![20.0, 30.0, 40.0]);
        assert_eq!(levels(20.0, 40.0, 10.0), vec![20.0, 30.0, 40.0]);
        assert!(levels(47.0, 12.0, 10.0).is_empty(), "reversed range");
        assert!(levels(0.0, 10.0, 0.0).is_empty(), "zero interval");
        assert!(levels(f64::NAN, 10.0, 5.0).is_empty(), "nan range");
    }

    #[test]
    fn a_flat_grid_has_no_contours() {
        let grid = unit_grid(6, 6, |_, _| 100.0);
        assert!(contours(&grid, 10.0).is_empty());
    }

    #[test]
    fn a_cone_gives_one_closed_ring_per_inner_level() {
        // v = 50.5 - r about the centre, so no node sits exactly on a level.
        // The rings at 40, 45 and 50 m have radii 10.5, 5.5 and 0.5 nodes and
        // lie wholly inside the 31-node grid. Outer levels would run off it.
        let centre = (15.0_f64, 15.0_f64);
        let grid = unit_grid(31, 31, |i, j| {
            let r = ((i as f64 - centre.0).powi(2) + (j as f64 - centre.1).powi(2)).sqrt();
            (50.5 - r) as f32
        });
        let found: Vec<f64> = contours(&grid, 5.0).iter().map(|l| l.level_m).collect();
        for level in [40.0, 45.0, 50.0] {
            assert!(
                found.contains(&level),
                "level {level} is produced: {found:?}"
            );
        }
        for level in [40.0, 45.0, 50.0] {
            let lines = contour_level(&grid, level);
            assert_eq!(lines.len(), 1, "one line at {level} m");
            let line = &lines[0];
            let radius = 50.5 - level;
            let first = line.points.first().copied().expect("points");
            let last = line.points.last().copied().expect("points");
            assert_eq!(first, last, "ring at {level} m is closed");
            for &(lon, lat) in &line.points {
                let r = ((lon - centre.0).powi(2) + (lat - centre.1).powi(2)).sqrt();
                assert!(
                    (r - radius).abs() < 0.25,
                    "point at radius {r}, expected {radius}"
                );
            }
        }
    }

    #[test]
    fn a_ramp_gives_one_open_vertical_line() {
        let grid = unit_grid(11, 4, |i, _| i as f32);
        let lines = contour_level(&grid, 5.5);
        assert_eq!(lines.len(), 1);
        let line = &lines[0];
        assert!(line.points.iter().all(|&(lon, _)| (lon - 5.5).abs() < 1e-9));
        let first = line.points.first().unwrap();
        let last = line.points.last().unwrap();
        assert_ne!(first, last, "an open line does not close");
        let ys = [first.1, last.1];
        assert!(
            ys.contains(&0.0) && ys.contains(&3.0),
            "spans the full height: {ys:?}"
        );
    }

    #[test]
    fn nodata_cells_are_never_contoured_across() {
        let grid = unit_grid(6, 5, |i, j| if j == 0 { -32767.0 } else { i as f32 });
        let lines = contour_level(&grid, 2.5);
        assert!(!lines.is_empty());
        for line in &lines {
            for &(_, lat) in &line.points {
                assert!(lat >= 1.0, "a point at lat {lat} lies in the nodata row");
            }
        }
    }

    #[test]
    fn simplify_drops_points_on_a_straight_run() {
        let line = [(0.0, 47.0), (0.5, 47.0), (1.0, 47.0), (2.0, 47.0)];
        assert_eq!(simplify(&line, 1e-6).len(), 2);
        let bent = [(0.0, 47.0), (1.0, 47.5), (2.0, 47.0)];
        assert_eq!(simplify(&bent, 1e-3).len(), 3, "a real bend is kept");
        assert_eq!(
            simplify(&bent, 0.0).len(),
            3,
            "zero tolerance keeps everything"
        );
    }

    #[test]
    fn geojson_round_trips_through_a_json_parser() {
        let lines = vec![
            ContourLine {
                level_m: 50.0,
                points: vec![(28.0, 47.0), (28.5, 47.5)],
            },
            ContourLine {
                level_m: 60.0,
                points: vec![(28.1, 47.1), (28.2, 47.2), (28.1, 47.1)],
            },
        ];
        let text = to_geojson(&lines, 50.0);
        let value: serde_json::Value = serde_json::from_str(&text).expect("valid JSON");
        assert_eq!(value["type"], "FeatureCollection");
        let features = value["features"].as_array().expect("features");
        assert_eq!(features.len(), 2);
        assert_eq!(features[0]["properties"]["ele"], 50);
        assert_eq!(features[0]["properties"]["index"], true);
        assert_eq!(features[1]["properties"]["index"], false);
        assert_eq!(features[0]["geometry"]["type"], "LineString");
        assert_eq!(features[1]["geometry"]["coordinates"][2][0], 28.1);
    }
}
