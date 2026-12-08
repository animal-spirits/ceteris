//! GPU-ready fill buffers for the map (ADR 0010): triangulated polygons in Web Mercator.
//!
//! The map uploads a file once and recolours features through a texture indexed by feature, so
//! an update never re-tessellates or rewrites vertex data. Layout, all little-endian:
//!
//! ```text
//! magic   b"CFIL"
//! u32     format version (1)
//! u32     vertices V
//! u32     indices I (a multiple of 3)
//! u32     features F
//! f32     x, y for each vertex (Web Mercator, 0 to 1, y down), 2V values
//! u32     feature index of each vertex, V values
//! u32     triangle indices, I values
//! ```

use std::collections::{BTreeMap, btree_map::Entry};
use std::f64::consts::PI;
use std::path::Path;

use earcut::Earcut;
use geo::{MultiPolygon, Polygon};

pub const MAGIC: &[u8; 4] = b"CFIL";
pub const VERSION: u32 = 1;
pub const MAX_LAT: f64 = 85.0511287798066;
/// On the globe a triangle is drawn as a flat chord; edges longer than this (in Mercator units,
/// about 1.4 degrees at the equator) are split so fills stay on the surface.
pub const MAX_EDGE: f64 = 0.004;

// Per file, cap both vertices and triangles. This allows up to 144 MB of CFIL payload,
// with headroom above the 58.8 MB county fill measured in ADR 0010.
const MAX_FILL_ELEMENTS: usize = 6_000_000;
const VERTEX_LIMIT: &str = "fill vertex limit exceeded";
const TRIANGLE_LIMIT: &str = "fill triangle limit exceeded";

type Mesh = (Vec<[f64; 2]>, Vec<u32>);

pub fn mercator(lon: f64, lat: f64) -> [f64; 2] {
    let lat = lat.clamp(-MAX_LAT, MAX_LAT);
    let x = (lon + 180.0) / 360.0;
    let y = 0.5 - libm::log(libm::tan(PI / 4.0 + lat.to_radians() / 2.0)) / (2.0 * PI);
    [x, y]
}

/// Vertices (projected) and triangle indices of one polygon with holes; rings of fewer than
/// three distinct vertices are left out.
pub fn triangulate(poly: &Polygon) -> (Vec<[f64; 2]>, Vec<u32>) {
    let rings = std::iter::once(poly.exterior()).chain(poly.interiors());
    let mut xy = Vec::new();
    let mut starts = Vec::new();
    for ring in rings {
        let open = &ring.0[..ring.0.len().saturating_sub(1)];
        if open.len() < 3 {
            continue;
        }
        starts.push(xy.len() as u32);
        xy.extend(open.iter().map(|c| mercator(c.x, c.y)));
    }
    let mut tri = Vec::new();
    if !starts.is_empty() {
        Earcut::new().earcut(xy.iter().copied(), &starts[1..], &mut tri);
    }
    (xy, tri)
}

fn squared(a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (a[0] - b[0], a[1] - b[1]);
    dx * dx + dy * dy
}

/// Splits long edges at their midpoints until none exceeds `max_edge`.
///
/// Whether an edge splits depends only on the edge, so the two triangles sharing it split it the
/// same way and no cracks open between them.
///
/// Returns an error for invalid input or if subdivision would exceed the fill limits.
pub fn subdivide(xy: Vec<[f64; 2]>, tri: Vec<u32>, max_edge: f64) -> Result<Mesh, &'static str> {
    subdivide_bounded(xy, tri, max_edge, MAX_FILL_ELEMENTS, MAX_FILL_ELEMENTS)
}

fn subdivide_bounded(
    mut xy: Vec<[f64; 2]>,
    tri: Vec<u32>,
    max_edge: f64,
    vertex_limit: usize,
    triangle_limit: usize,
) -> Result<Mesh, &'static str> {
    let (triangles, remainder) = tri.as_chunks::<3>();
    if xy.len() > vertex_limit {
        return Err(VERTEX_LIMIT);
    }
    if triangles.len() > triangle_limit {
        return Err(TRIANGLE_LIMIT);
    }
    if !max_edge.is_finite()
        || max_edge <= 0.0
        || !remainder.is_empty()
        || tri.iter().any(|&i| i as usize >= xy.len())
        || xy.iter().flatten().any(|v| !v.is_finite())
    {
        return Err("invalid subdivision input");
    }
    let short = |t: &[u32; 3]| {
        (0..3).all(|k| squared(xy[t[k] as usize], xy[t[(k + 2) % 3] as usize]).sqrt() <= max_edge)
    };
    if triangles.iter().all(short) {
        return Ok((xy, tri));
    }
    let limit = max_edge * max_edge;
    let mut mid: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    let mut midpoint =
        |xy: &mut Vec<[f64; 2]>, a: u32, b: u32| match mid.entry((a.min(b), a.max(b))) {
            Entry::Occupied(entry) => Ok(*entry.get()),
            Entry::Vacant(entry) => {
                if xy.len() == vertex_limit {
                    return Err(VERTEX_LIMIT);
                }
                let i = xy.len() as u32;
                let (p, q) = (xy[a as usize], xy[b as usize]);
                xy.push([(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0]);
                entry.insert(i);
                Ok(i)
            }
        };
    let long = |xy: &[[f64; 2]], a: u32, b: u32| squared(xy[a as usize], xy[b as usize]) > limit;
    let mut out = Vec::with_capacity(tri.len());
    // Each split replaces one triangle with at least two. Counting pending and finished
    // triangles bounds both storage and work: at most 2 * triangle_limit nodes are visited.
    let mut remaining = triangle_limit - triangles.len();
    let mut stack = triangles.to_vec();
    let mut reserve_split = |extra| -> Result<(), &'static str> {
        remaining = remaining.checked_sub(extra).ok_or(TRIANGLE_LIMIT)?;
        Ok(())
    };
    while let Some([mut a, mut b, mut c]) = stack.pop() {
        let (la, lb, lc) = (long(&xy, a, b), long(&xy, b, c), long(&xy, c, a));
        if !(la || lb || lc) {
            out.extend([a, b, c]);
        } else if la && lb && lc {
            reserve_split(3)?;
            let ab = midpoint(&mut xy, a, b)?;
            let bc = midpoint(&mut xy, b, c)?;
            let ca = midpoint(&mut xy, c, a)?;
            stack.extend([[a, ab, ca], [ab, b, bc], [ca, bc, c], [ab, bc, ca]]);
        } else {
            // Rotate so (a, b) is long, then split it; the other edges are handled on recursion.
            while !long(&xy, a, b) {
                (a, b, c) = (b, c, a);
            }
            reserve_split(1)?;
            let m = midpoint(&mut xy, a, b)?;
            stack.extend([[a, m, c], [m, b, c]]);
        }
    }
    Ok((xy, out))
}

/// Vertex and triangle counts of a written fill file.
#[derive(Debug, PartialEq)]
pub struct Stats {
    pub vertices: usize,
    pub triangles: usize,
}

/// Writes the fill buffers of `geoms`, one feature each, to `path`.
///
/// Coordinates must be in geographic degrees. Invalid coordinates or meshes exceeding
/// the fill limits are rejected before writing the file.
pub fn write(path: &Path, geoms: &[MultiPolygon]) -> Result<Stats, String> {
    write_bounded(path, geoms, MAX_FILL_ELEMENTS)
}

fn write_bounded(path: &Path, geoms: &[MultiPolygon], limit: usize) -> Result<Stats, String> {
    let (mut xy, mut feature, mut index) = (Vec::new(), Vec::new(), Vec::new());
    for (f, g) in geoms.iter().enumerate() {
        for (p, poly) in g.iter().enumerate() {
            let fail = |why| format!("{}: feature {f}, polygon {p}: {why}", path.display());
            let vertex_limit = limit - xy.len();
            let mut projected_vertices = 0;
            for ring in std::iter::once(poly.exterior()).chain(poly.interiors()) {
                if ring
                    .0
                    .iter()
                    .any(|c| !(-180.0..=180.0).contains(&c.x) || !(-90.0..=90.0).contains(&c.y))
                {
                    return Err(fail("coordinate outside finite longitude/latitude bounds"));
                }
                let open_len = ring.0.len().saturating_sub(1);
                if open_len >= 3 {
                    if open_len > vertex_limit - projected_vertices {
                        return Err(fail(VERTEX_LIMIT));
                    }
                    projected_vertices += open_len;
                }
            }
            let (v, t) = triangulate(poly);
            if t.is_empty() {
                continue;
            }
            let (v, t) = subdivide_bounded(v, t, MAX_EDGE, vertex_limit, limit - index.len() / 3)
                .map_err(fail)?;
            let base = xy.len() as u32;
            feature.extend(std::iter::repeat_n(f as u32, v.len()));
            index.extend(t.iter().map(|i| i + base));
            xy.extend(v);
        }
    }
    let count = |n: usize| u32::try_from(n).map_err(|e| format!("{}: {e}", path.display()));
    let mut bytes = MAGIC.to_vec();
    for v in [
        VERSION,
        count(xy.len())?,
        count(index.len())?,
        count(geoms.len())?,
    ] {
        bytes.extend(v.to_le_bytes());
    }
    bytes.extend(xy.iter().flatten().flat_map(|&v| (v as f32).to_le_bytes()));
    bytes.extend(feature.iter().flat_map(|v| v.to_le_bytes()));
    bytes.extend(index.iter().flat_map(|v| v.to_le_bytes()));
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(Stats {
        vertices: xy.len(),
        triangles: index.len() / 3,
    })
}

/// A decoded fill file.
#[derive(Debug, PartialEq)]
pub struct Fill {
    pub xy: Vec<[f32; 2]>,
    pub feature: Vec<u32>,
    pub index: Vec<u32>,
    pub features: u32,
}

pub fn read(path: &Path) -> Result<Fill, String> {
    let fail = |e: &str| format!("{}: {e}", path.display());
    let data = std::fs::read(path).map_err(|e| fail(&e.to_string()))?;
    if data.get(..4) != Some(MAGIC.as_slice()) || data.len() < 20 {
        return Err(fail("not a fill file"));
    }
    let words: Vec<u32> = data[4..]
        .as_chunks::<4>()
        .0
        .iter()
        .map(|b| u32::from_le_bytes(*b))
        .collect();
    let [version, v, i, f] = [words[0], words[1], words[2], words[3]];
    if version != VERSION {
        return Err(fail(&format!("format version {version}")));
    }
    let (v, i) = (v as usize, i as usize);
    if data.len() != 20 + 12 * v + 4 * i {
        return Err(fail("length does not match the header"));
    }
    let body = &words[4..];
    Ok(Fill {
        xy: body[..2 * v]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|p| p.map(f32::from_bits))
            .collect(),
        feature: body[2 * v..3 * v].to_vec(),
        index: body[3 * v..].to_vec(),
        features: f,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use geo::{Area, BooleanOps, LineString, Rect, coord};

    fn square(x0: f64, y0: f64, x1: f64, y1: f64) -> Polygon {
        Rect::new(coord! { x: x0, y: y0 }, coord! { x: x1, y: y1 }).to_polygon()
    }

    fn tri_area(xy: &[[f64; 2]], t: &[u32]) -> f64 {
        t.as_chunks::<3>()
            .0
            .iter()
            .map(|&[a, b, c]| {
                let (a, b, c) = (xy[a as usize], xy[b as usize], xy[c as usize]);
                ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.0
            })
            .sum()
    }

    fn projected(ring: &LineString) -> Polygon {
        Polygon::new(
            ring.0
                .iter()
                .map(|c| {
                    let [x, y] = mercator(c.x, c.y);
                    coord! { x: x, y: y }
                })
                .collect(),
            vec![],
        )
    }

    #[test]
    fn fill_buffers_round_trip_and_cover_their_polygons() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("x.fill");
        let donut = square(0.0, 0.0, 20.0, 10.0).difference(&square(5.0, 2.0, 8.0, 6.0));
        let geoms = [
            donut,
            MultiPolygon(vec![
                square(30.0, 30.0, 31.0, 31.0),
                square(40.0, 30.0, 42.0, 31.0),
            ]),
        ];
        let stats = write(&path, &geoms).unwrap();
        let fill = read(&path).unwrap();
        assert_eq!(fill.features, 2);
        assert_eq!(fill.feature.len(), fill.xy.len());
        assert_eq!(stats.vertices, fill.xy.len());
        assert_eq!(stats.triangles * 3, fill.index.len());
        assert_eq!(
            fill.feature
                .iter()
                .collect::<std::collections::BTreeSet<_>>(),
            [0, 1].iter().collect()
        );
        let xy: Vec<[f64; 2]> = fill.xy.iter().map(|p| p.map(f64::from)).collect();
        for (f, g) in geoms.iter().enumerate() {
            let mine: Vec<u32> = fill
                .index
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|t| t.iter().all(|&i| fill.feature[i as usize] == f as u32))
                .flatten()
                .copied()
                .collect();
            let expected: f64 = g
                .iter()
                .map(|p| {
                    projected(p.exterior()).unsigned_area()
                        - p.interiors()
                            .iter()
                            .map(|r| projected(r).unsigned_area())
                            .sum::<f64>()
                })
                .sum();
            let got = tri_area(&xy, &mine);
            assert!((got / expected - 1.0).abs() < 1e-4, "{got} vs {expected}");
        }
    }

    #[test]
    fn read_rejects_a_file_longer_or_shorter_than_its_header_says() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.fill");
        let square = MultiPolygon(vec![
            Rect::new(coord! { x: 0.0, y: 0.0 }, coord! { x: 1.0, y: 1.0 }).to_polygon(),
        ]);
        write(&path, &[square]).unwrap();
        let bytes = std::fs::read(&path).unwrap();
        assert!(read(&path).is_ok());
        for bad in [
            &bytes[..bytes.len() - 1],
            &[&bytes[..], &[0][..]].concat(),
            &[&bytes[..], &[0; 4][..]].concat(),
        ] {
            std::fs::write(&path, bad).unwrap();
            assert!(
                read(&path).unwrap_err().contains("length does not match"),
                "{}",
                bad.len()
            );
        }
    }

    #[test]
    fn invalid_coordinates_in_exteriors_and_holes_leave_the_file_untouched() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("invalid.fill");
        std::fs::write(&path, b"existing").unwrap();
        let exterior = square(-10.0, -10.0, 10.0, 10.0);
        for [x, y] in [
            [181.0, 0.0],
            [-181.0, 0.0],
            [0.0, 91.0],
            [0.0, -91.0],
            [f64::NAN, 0.0],
            [0.0, f64::INFINITY],
        ] {
            let ring = LineString::from(vec![(1.0, 1.0), (2.0, 1.0), (x, y), (1.0, 1.0)]);
            for poly in [
                Polygon::new(ring.clone(), vec![]),
                Polygon::new(exterior.exterior().clone(), vec![ring]),
            ] {
                let err = write(&path, &[MultiPolygon(vec![poly])]).unwrap_err();
                assert!(err.contains("longitude/latitude"), "{err}");
            }
        }
        assert_eq!(std::fs::read(&path).unwrap(), b"existing");
    }

    #[test]
    fn subdivision_rejects_growth_past_either_limit() {
        let xy = vec![[0.0, 0.0], [0.006, 0.0], [0.0, 0.006]];
        let tri = vec![0, 1, 2];
        assert_eq!(
            subdivide_bounded(xy.clone(), tri.clone(), MAX_EDGE, 3, 100),
            Err(VERTEX_LIMIT)
        );
        assert_eq!(
            subdivide_bounded(xy, tri, MAX_EDGE, 100, 3),
            Err(TRIANGLE_LIMIT)
        );
    }

    #[test]
    fn fill_limit_is_shared_by_features() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("budget.fill");
        let geoms = [
            MultiPolygon(vec![square(0.0, 0.0, 0.1, 0.1)]),
            MultiPolygon(vec![square(1.0, 1.0, 1.1, 1.1)]),
        ];
        let err = write_bounded(&path, &geoms, 7).unwrap_err();
        assert!(
            err.contains("feature 1, polygon 0: fill vertex limit"),
            "{err}"
        );
        assert!(!path.exists());
        assert_eq!(write_bounded(&path, &geoms, 8).unwrap().vertices, 8);
    }

    #[test]
    fn subdivision_bounds_edges_and_leaves_no_cracks() {
        // Two triangles sharing a long diagonal must split it at the same points.
        let xy = vec![[0.0, 0.0], [0.03, 0.0], [0.03, 0.02], [0.0, 0.02]];
        let (v, t) = subdivide(xy, vec![0, 1, 2, 0, 2, 3], MAX_EDGE).unwrap();
        let longest = t
            .as_chunks::<3>()
            .0
            .iter()
            .flat_map(|&[a, b, c]| [(a, b), (b, c), (c, a)])
            .map(|(a, b)| squared(v[a as usize], v[b as usize]).sqrt())
            .fold(0.0, f64::max);
        assert!(longest <= MAX_EDGE);
        assert!((tri_area(&v, &t) - 0.03 * 0.02).abs() < 1e-15);
        let mut edges: BTreeMap<(u32, u32), u32> = BTreeMap::new();
        for &[a, b, c] in t.as_chunks::<3>().0 {
            for (p, q) in [(a, b), (b, c), (c, a)] {
                *edges.entry((p.min(q), p.max(q))).or_default() += 1;
            }
        }
        // Each boundary edge lies on the square's outline: no T-junction gaps inside.
        let on_outline = |p: [f64; 2]| {
            [p[0], p[0] - 0.03, p[1], p[1] - 0.02]
                .iter()
                .any(|d| d.abs() < 1e-12)
        };
        for ((a, b), k) in edges {
            if k == 1 {
                assert!(on_outline(v[a as usize]) && on_outline(v[b as usize]));
            }
        }
    }

    #[test]
    fn short_edges_leave_the_triangulation_as_it_is() {
        let xy = vec![[0.0, 0.0], [0.001, 0.0], [0.0, 0.001]];
        assert_eq!(
            subdivide(xy.clone(), vec![0, 1, 2], MAX_EDGE).unwrap(),
            (xy, vec![0, 1, 2])
        );
    }

    #[test]
    fn mercator_clamps_the_poles_and_maps_the_equator_to_the_middle() {
        assert_eq!(mercator(0.0, 0.0), [0.5, 0.5]);
        assert_eq!(mercator(-180.0, 90.0), mercator(-180.0, MAX_LAT));
        let [_, top] = mercator(0.0, 90.0);
        assert!(top.abs() < 1e-12);
    }
}
