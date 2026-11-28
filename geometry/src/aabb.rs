use util::{HitResult, Interval, Point, Ray, Vec3};

use crate::{
    bounds::{Axis, Bounds},
    hittable::{Hittable, HittableType},
};

const MIN_CHILDREN: usize = 8;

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
        let bounds = Self::calc_bounds(&children);

        let num_children = children.len();
        if num_children <= MIN_CHILDREN {
            return AABB {
                aabb_type: AABBType::Leaf(children),
                bounds,
            };
        }

        let longest_axis = bounds.longest_axis();

        let mut sorted_tris = children;
        sorted_tris.sort_by(|a, b| {
            let ac = (a.get_bounds().min + a.get_bounds().max) * 0.5;
            let bc = (b.get_bounds().min + b.get_bounds().max) * 0.5;
            match longest_axis {
                Axis::X => ac.x.total_cmp(&bc.x),
                Axis::Y => ac.y.total_cmp(&bc.y),
                Axis::Z => ac.z.total_cmp(&bc.z),
            }
        });

        let mid = num_children / 2;
        let right_tris = sorted_tris.split_off(mid);
        let left_tris = sorted_tris;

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

    fn calc_bounds(hittables: &[HittableType]) -> Bounds {
        let mut bounds = Bounds {
            min: Vec3::new(f32::INFINITY, f32::INFINITY, f32::INFINITY),
            max: Vec3::new(f32::NEG_INFINITY, f32::NEG_INFINITY, f32::NEG_INFINITY),
        };

        for tri in hittables {
            bounds.expand_to_contain(tri);
        }

        bounds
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

        match &self.aabb_type {
            AABBType::Recursive(c) => c.hit(ray, interval),
            AABBType::Leaf(children) => {
                let mut best_hit: Option<HitResult> = None;
                let mut t_max = interval.max;

                for child in children {
                    if let Some(hit) = child.hit(
                        ray,
                        &Interval {
                            min: interval.min,
                            max: t_max,
                        },
                    ) && (best_hit.is_none() || hit.t < best_hit.as_ref().unwrap().t)
                    {
                        best_hit = Some(hit);
                        t_max = best_hit.as_ref().unwrap().t;
                    }
                }

                best_hit
            }
        }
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
            AABBType::Leaf(children) => Self::calc_bounds(children),
        };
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

                if let Some(hit) = first.hit(ray, interval) {
                    return Some(if hit.t < far_bounds.min {
                        hit
                    } else {
                        match second.hit(ray, &Interval::new(interval.min, hit.t)) {
                            Some(hit2) if hit2.t < hit.t => hit2,
                            _ => hit,
                        }
                    });
                }

                second.hit(ray, interval)
            }
            (Some(_), None) => self.left.hit(ray, interval),
            (None, Some(_)) => self.right.hit(ray, interval),
            (None, None) => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use util::Vec3;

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
