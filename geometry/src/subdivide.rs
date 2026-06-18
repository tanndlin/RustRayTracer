use std::collections::HashMap;

use util::{Normalized, Point, Vec3};

use crate::tri::Tri;

fn next_corner(c: usize) -> usize {
    if c % 3 == 2 { c - 2 } else { c + 1 }
}

fn prev_corner(c: usize) -> usize {
    next_corner(next_corner(c))
}

// Trick to store the from key in the higher 32 bits
// and to key in lower 32 bits, so the key is directional
fn edge_key(from: usize, to: usize) -> u64 {
    ((from as u64) << 32) | (to as u64 & 0xffff_ffff)
}

// Order-independent key for an edge, used to ensure only one new
// vertex is created per edge during subdivision.
fn undirected_edge_key(a: usize, b: usize) -> u64 {
    edge_key(a.min(b), a.max(b))
}

fn position_key(p: Point) -> (u32, u32, u32) {
    (p.x.to_bits(), p.y.to_bits(), p.z.to_bits())
}

fn build_corner_table(tris: &[Tri]) -> (Vec<Point>, Vec<usize>) {
    let mut positions = Vec::new();
    let mut index_of = HashMap::new();
    let mut corner_vertex = Vec::with_capacity(tris.len() * 3);

    for tri in tris {
        for p in tri.positions() {
            let index = *index_of.entry(position_key(p)).or_insert_with(|| {
                positions.push(p);
                positions.len() - 1
            });
            corner_vertex.push(index);
        }
    }

    (positions, corner_vertex)
}

// Opposite corner on the opposite triangle. Returns None for boundary edges.
fn build_opposite(corner_vertex: &[usize]) -> Vec<Option<usize>> {
    // The edge opposite corner c connects the other two vertices of its
    // triangle, V[next(c)] and V[prev(c)]. Since winding is consistently
    // CCW, the neighboring triangle across that edge traverses it in the
    // opposite direction, so map each directed edge to its corner, then
    // look up the reversed edge to find the opposite corner.
    let mut edge_to_corner = HashMap::with_capacity(corner_vertex.len());
    for c in 0..corner_vertex.len() {
        let v_next = corner_vertex[next_corner(c)];
        let v_prev = corner_vertex[prev_corner(c)];
        edge_to_corner.insert(edge_key(v_next, v_prev), c);
    }

    (0..corner_vertex.len())
        .map(|c| {
            let v_next = corner_vertex[next_corner(c)];
            let v_prev = corner_vertex[prev_corner(c)];
            edge_to_corner.get(&edge_key(v_prev, v_next)).copied()
        })
        .collect()
}

/// butterfly stencil: `1/2*(a+b) + 1/8*(apex1+apex2) - 1/16*(wing1+wing2+wing3+wing4)`.
fn compute_edge_positions(
    positions: &[Point],
    corner_vertex: &[usize],
    opposite: &[Option<usize>],
) -> HashMap<u64, Point> {
    const OMEGA: f32 = 0.0625; // 1/16

    let mut edge_positions = HashMap::new();

    for c in 0..corner_vertex.len() {
        let a = corner_vertex[next_corner(c)];
        let b = corner_vertex[prev_corner(c)];
        let key = undirected_edge_key(a, b);
        if edge_positions.contains_key(&key) {
            continue;
        }

        let midpoint = (positions[a] + positions[b]) * 0.5;

        let wings = opposite[c].and_then(|opp| {
            let wing1 = opposite[prev_corner(c)]?;
            let wing2 = opposite[next_corner(c)]?;
            let wing3 = opposite[prev_corner(opp)]?;
            let wing4 = opposite[next_corner(opp)]?;
            Some((
                corner_vertex[c],
                corner_vertex[opp],
                [
                    corner_vertex[wing1],
                    corner_vertex[wing2],
                    corner_vertex[wing3],
                    corner_vertex[wing4],
                ],
            ))
        });

        let new_pos = match wings {
            Some((apex1, apex2, wings)) => {
                let apex_sum = (positions[apex1] + positions[apex2]) * (2.0 * OMEGA);
                let wing_sum = (positions[wings[0]]
                    + positions[wings[1]]
                    + positions[wings[2]]
                    + positions[wings[3]])
                    * OMEGA;
                midpoint + apex_sum - wing_sum
            }
            None => midpoint,
        };

        edge_positions.insert(key, new_pos);
    }

    edge_positions
}

fn midpoint_normal(a: Vec3<Normalized>, b: Vec3<Normalized>) -> Vec3<Normalized> {
    (a + b).normalize()
}

fn midpoint_tangent(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    let dir = Vec3::new(a[0] + b[0], a[1] + b[1], a[2] + b[2]).normalize();
    [dir.x, dir.y, dir.z, a[3]]
}

pub(crate) fn butterfly_subdivide(tris: &[Tri]) -> Vec<Tri> {
    // Logical vertex order per source triangle: [p0, p1, p2, mid(0,1), mid(1,2), mid(2,0)]
    const SUB_TRIS: [[usize; 3]; 4] = [[0, 3, 5], [3, 1, 4], [5, 4, 2], [3, 4, 5]];

    let (positions, corner_vertex) = build_corner_table(tris);
    let opposite = build_opposite(&corner_vertex);
    let edge_positions = compute_edge_positions(&positions, &corner_vertex, &opposite);

    let mut result = Vec::with_capacity(tris.len() * 4);

    for (t, tri) in tris.iter().enumerate() {
        let [p0, p1, p2] = tri.positions();
        let idx0 = corner_vertex[t * 3];
        let idx1 = corner_vertex[t * 3 + 1];
        let idx2 = corner_vertex[t * 3 + 2];

        let e01 = edge_positions[&undirected_edge_key(idx0, idx1)];
        let e12 = edge_positions[&undirected_edge_key(idx1, idx2)];
        let e20 = edge_positions[&undirected_edge_key(idx2, idx0)];

        let sub_positions = [p0, p1, p2, e01, e12, e20];

        let sub_normals = tri.normals.map(|(n0, n1, n2)| {
            [
                n0,
                n1,
                n2,
                midpoint_normal(n0, n1),
                midpoint_normal(n1, n2),
                midpoint_normal(n2, n0),
            ]
        });

        let sub_uvs = tri.uvs.map(|(uv0, uv1, uv2)| {
            [
                uv0,
                uv1,
                uv2,
                (uv0 + uv1) * 0.5,
                (uv1 + uv2) * 0.5,
                (uv2 + uv0) * 0.5,
            ]
        });

        let sub_tangents = tri.tangents().map(|[t0, t1, t2]| {
            [
                t0,
                t1,
                t2,
                midpoint_tangent(t0, t1),
                midpoint_tangent(t1, t2),
                midpoint_tangent(t2, t0),
            ]
        });

        let material_index = tri.material_index();

        for [ia, ib, ic] in SUB_TRIS {
            let normals = sub_normals.map(|n| (n[ia], n[ib], n[ic]));
            let uvs = sub_uvs.map(|uv| (uv[ia], uv[ib], uv[ic]));
            let tangents = sub_tangents.map(|t| [t[ia], t[ib], t[ic]]);

            result.push(Tri::new(
                sub_positions[ia],
                sub_positions[ib],
                sub_positions[ic],
                normals,
                uvs,
                tangents,
                material_index,
            ));
        }
    }

    result
}
