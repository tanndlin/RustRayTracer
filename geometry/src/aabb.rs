use util::{HitResult, Interval, Point, Ray, Vec3};

use crate::{
    bounds::{Axis, Bounds},
    hittable::{Hittable, HittableType},
};

const MAX_LEAF_SIZE: usize = 8;

#[derive(Debug)]
pub enum AABBType {
    Recursive(RecursiveAABB),
    Leaf(Vec<HittableType>),
}

#[derive(Debug)]
#[allow(clippy::upper_case_acronyms)]
pub struct AABB {
    pub aabb_type: AABBType,
    pub bounds: Bounds,
}

impl AABB {
    pub fn new(children: Vec<HittableType>) -> Self {
        let bounds = Bounds::from(children.as_slice());

        let num_children = children.len();
        if num_children <= MAX_LEAF_SIZE {
            return AABB {
                aabb_type: AABBType::Leaf(children),
                bounds,
            };
        }

        // Twice the centroid along the split axis; the factor of 2 doesn't affect ordering
        let longest_axis = bounds.longest_axis();
        let centroid = |h: &HittableType| {
            let Bounds { min, max } = h.get_bounds();
            match longest_axis {
                Axis::X => min.x + max.x,
                Axis::Y => min.y + max.y,
                Axis::Z => min.z + max.z,
            }
        };

        // Median split: only the partition around `mid` matters, not a full sort
        let mid = num_children / 2;
        let mut left_tris = children;
        left_tris.select_nth_unstable_by(mid, |a, b| centroid(a).total_cmp(&centroid(b)));
        let right_tris = left_tris.split_off(mid);

        let left_aabb = AABB::new(left_tris);
        let right_aabb = AABB::new(right_tris);
        AABB {
            aabb_type: AABBType::Recursive(RecursiveAABB::new(
                Box::new(left_aabb),
                Box::new(right_aabb),
            )),
            bounds,
        }
    }

    pub fn debug_hit_count(&self, ray: &Ray, interval: &Interval) -> u32 {
        if self.bounds.hit(ray, interval).is_none() {
            return 0;
        }
        match &self.aabb_type {
            AABBType::Recursive(c) => {
                1 + c.left.debug_hit_count(ray, interval) + c.right.debug_hit_count(ray, interval)
            }
            AABBType::Leaf(children) => {
                1 + children
                    .iter()
                    .map(|c| c.debug_hit_count(ray, interval))
                    .sum::<u32>()
            }
        }
    }

    pub fn get_depth(&self) -> usize {
        match &self.aabb_type {
            AABBType::Recursive(c) => 1 + c.left.get_depth().max(c.right.get_depth()),
            AABBType::Leaf(_) => 1,
        }
    }

    pub fn get_max_leaf_size(&self) -> usize {
        match &self.aabb_type {
            AABBType::Recursive(c) => c.left.get_max_leaf_size().max(c.right.get_max_leaf_size()),
            AABBType::Leaf(children) => children.len(),
        }
    }

    pub fn get_children(&self) -> Vec<&HittableType> {
        // Returns a slice of the children hittables if this AABB is a leaf, otherwise returns an empty slice.
        match &self.aabb_type {
            AABBType::Recursive(r) => r
                .left
                .get_children()
                .into_iter()
                .chain(r.right.get_children())
                .collect(),
            AABBType::Leaf(children) => children.iter().collect(),
        }
    }

    pub fn into_children(self) -> Vec<HittableType> {
        match self.aabb_type {
            AABBType::Recursive(r) => {
                let mut children = r.left.into_children();
                children.append(&mut r.right.into_children());
                children
            }
            AABBType::Leaf(children) => children,
        }
    }
}

impl Hittable for AABB {
    fn hit(&self, ray: &Ray, interval: &Interval) -> Option<HitResult> {
        self.bounds.hit(ray, interval)?;
        self.hit_contents(ray, interval)
    }

    fn get_bounds(&self) -> &Bounds {
        &self.bounds
    }

    fn translate(&mut self, vec: &Vec3) {
        match &mut self.aabb_type {
            AABBType::Recursive(c) => {
                c.left.translate(vec);
                c.right.translate(vec);
            }
            AABBType::Leaf(children) => {
                for child in children {
                    child.translate(vec);
                }
            }
        }
        self.recompute_bounds();
    }

    fn scale(&mut self, vec: &Vec3) {
        match &mut self.aabb_type {
            AABBType::Recursive(c) => {
                c.left.scale(vec);
                c.right.scale(vec);
            }
            AABBType::Leaf(children) => {
                for child in children {
                    child.scale(vec);
                }
            }
        }
        self.recompute_bounds();
    }

    fn rotate(&mut self, axis: &Vec3, angle_rad: f32) {
        match &mut self.aabb_type {
            AABBType::Recursive(c) => {
                c.left.rotate(axis, angle_rad);
                c.right.rotate(axis, angle_rad);
            }
            AABBType::Leaf(children) => {
                for child in children {
                    child.rotate(axis, angle_rad);
                }
            }
        }
        self.recompute_bounds();
    }
}

impl AABB {
    /// Rebuilds this node's bounds from its (already up to date) children.
    fn recompute_bounds(&mut self) {
        self.bounds = match &self.aabb_type {
            AABBType::Recursive(c) => Bounds {
                min: Point::min(&c.left.bounds.min, &c.right.bounds.min),
                max: Point::max(&c.left.bounds.max, &c.right.bounds.max),
            },
            AABBType::Leaf(children) => Bounds::from(children.as_slice()),
        };
    }

    /// Intersects this node's contents, assuming the caller already tested its bounds.
    fn hit_contents(&self, ray: &Ray, interval: &Interval) -> Option<HitResult> {
        match &self.aabb_type {
            AABBType::Recursive(c) => c.hit(ray, interval),
            AABBType::Leaf(children) => {
                // Shrinking t_max as hits are found means each accepted hit is the closest so far
                let mut best_hit = None;
                let mut t_max = interval.max;
                for child in children {
                    if let Some(hit) = child.hit(ray, &Interval::new(interval.min, t_max)) {
                        t_max = hit.t;
                        best_hit = Some(hit);
                    }
                }
                best_hit
            }
        }
    }
}

#[derive(Debug)]
pub struct RecursiveAABB {
    pub left: Box<AABB>,
    pub right: Box<AABB>,
}

impl RecursiveAABB {
    pub fn new(left: Box<AABB>, right: Box<AABB>) -> Self {
        Self { left, right }
    }

    pub fn hit(&self, ray: &Ray, interval: &Interval) -> Option<HitResult> {
        let left_bounds = self.left.bounds.hit(ray, interval);
        let right_bounds = self.right.bounds.hit(ray, interval);

        match (left_bounds, right_bounds) {
            (Some(lb), Some(rb)) => {
                let (first, second, far_bounds) = if lb.min < rb.min {
                    (&self.left, &self.right, rb)
                } else {
                    (&self.right, &self.left, lb)
                };

                // Both children's bounds were tested above, so skip straight to their contents.
                // `second` is re-tested only when its box is narrowed by `first`'s hit.
                if let Some(hit) = first.hit_contents(ray, interval) {
                    return Some(if hit.t < far_bounds.min {
                        hit
                    } else {
                        match second.hit(ray, &Interval::new(interval.min, hit.t)) {
                            Some(hit2) if hit2.t < hit.t => hit2,
                            _ => hit,
                        }
                    });
                }

                second.hit_contents(ray, interval)
            }
            (Some(_), None) => self.left.hit_contents(ray, interval),
            (None, Some(_)) => self.right.hit_contents(ray, interval),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use util::{Interval, Ray, Vec3};

    use super::{AABB, AABBType};
    use crate::{Bounds, Hittable, HittableType, Tri};

    /// A row of small triangles along X: enough to force a few levels of recursion.
    fn row_of_tris() -> AABB {
        let tris = (0..40_u8)
            .map(|i| {
                let x = f32::from(i);
                HittableType::Tri(Tri::new(
                    Vec3::new(x, 0.0, 0.0),
                    Vec3::new(x + 1.0, 0.0, 0.0),
                    Vec3::new(x, 1.0, 0.5),
                    None,
                    None,
                    None,
                    None,
                ))
            })
            .collect();
        AABB::new(tris)
    }

    fn contains(outer: &Bounds, inner: &Bounds) -> bool {
        const EPS: f32 = 1e-4;
        outer.min.x <= inner.min.x + EPS
            && outer.min.y <= inner.min.y + EPS
            && outer.min.z <= inner.min.z + EPS
            && outer.max.x >= inner.max.x - EPS
            && outer.max.y >= inner.max.y - EPS
            && outer.max.z >= inner.max.z - EPS
    }

    /// Every node must contain each of its children, all the way down.
    fn assert_well_formed(node: &AABB) {
        let b = node.get_bounds();
        assert!(b.min.x <= b.max.x && b.min.y <= b.max.y && b.min.z <= b.max.z);
        match &node.aabb_type {
            AABBType::Recursive(c) => {
                assert!(contains(b, c.left.get_bounds()));
                assert!(contains(b, c.right.get_bounds()));
                assert_well_formed(&c.left);
                assert_well_formed(&c.right);
            }
            AABBType::Leaf(children) => {
                for child in children {
                    assert!(contains(b, child.get_bounds()));
                }
            }
        }
    }

    #[test]
    fn bounds_survive_rotation() {
        let mut aabb = row_of_tris();
        aabb.rotate(&Vec3::new(0.0, 0.0, 1.0), 45.0_f32.to_radians());
        assert_well_formed(&aabb);
        // A 45° turn about Z spreads the row across Y; the old code collapsed this.
        assert!(aabb.get_bounds().max.y - aabb.get_bounds().min.y > 20.0);
    }

    /// Deterministic xorshift so the test doesn't need an RNG dependency.
    struct XorShift(u64);

    impl XorShift {
        #[allow(clippy::cast_precision_loss)]
        fn next(&mut self) -> f32 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            (self.0 >> 40) as f32 / (1u64 << 24) as f32
        }

        fn vec(&mut self, scale: f32) -> Vec3 {
            Vec3::new(
                self.next() * scale,
                self.next() * scale,
                self.next() * scale,
            )
        }
    }

    #[test]
    fn hit_matches_brute_force() {
        let mut rng = XorShift(0x2545_F491_4F6C_DD1D);
        // Scattered, overlapping triangles so the tree has several levels of overlapping boxes
        let verts: Vec<[Vec3; 3]> = (0..300)
            .map(|_| {
                let c = rng.vec(20.0);
                [c, c + rng.vec(3.0), c + rng.vec(3.0)]
            })
            .collect();
        let make_tris = || {
            verts
                .iter()
                .map(|&[a, b, c]| HittableType::Tri(Tri::new(a, b, c, None, None, None, None)))
                .collect::<Vec<_>>()
        };
        let bvh = AABB::new(make_tris());
        let all = make_tris();

        let interval = Interval::new(1e-5, f32::INFINITY);
        let mut hits = 0;
        for _ in 0..5000 {
            let origin = rng.vec(40.0) - Vec3::from(10.0);
            let target = rng.vec(20.0);
            let ray = Ray::new(origin, (target - origin).normalize());

            let expected = all
                .iter()
                .filter_map(|tri| tri.hit(&ray, &interval))
                .map(|hit| hit.t)
                .min_by(f32::total_cmp);
            let actual = bvh.hit(&ray, &interval).map(|hit| hit.t);
            assert_eq!(actual, expected);
            hits += usize::from(expected.is_some());
        }
        assert!(
            hits > 500,
            "only {hits} rays hit; the test isn't exercising much"
        );
    }

    #[test]
    fn bounds_survive_negative_scale() {
        let mut aabb = row_of_tris();
        aabb.scale(&Vec3::new(-2.0, 1.0, 1.0));
        assert_well_formed(&aabb);
    }

    #[test]
    fn bounds_survive_translation() {
        let mut aabb = row_of_tris();
        aabb.translate(&Vec3::new(100.0, -50.0, 3.0));
        assert_well_formed(&aabb);
        assert!(aabb.get_bounds().min.x > 99.0);
    }
}
