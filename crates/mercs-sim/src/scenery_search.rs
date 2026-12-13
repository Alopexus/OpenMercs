//! Conservative groups above the existing scenery collision tests.
//!
//! This is an implementation index, not a recovered spatial-gather rule.
//! Leaves retain input order; neither traversal nor rejection changes ties.
//! Build from an immutable snapshot, then use only while its prefix is unchanged.
//! An appended suffix is always visited, in order. Invalid bounds/queries fail
//! open. On 64-bit, live nodes occupy less than 24 bytes per indexed target.

use crate::movement::Vector3;
use crate::projectiles::Target;

const LEAF_TARGETS: usize = 8;

#[derive(Debug, Clone)]
struct Group {
    min: Vector3,
    max: Vector3,
    start: usize,
    end: usize,
    escape: usize,
}

impl Group {
    fn may_meet(&self, from: Vector3, to: Vector3) -> bool {
        // Use the narrow phase's f32 slab arithmetic, including its parallel
        // threshold. A group's low/high enclose every child, so its interval
        // encloses theirs under the same monotone operations. Do not use a
        // tighter f64 geometric test: f32 boundary hits must still survive.
        let mut enter = f32::NEG_INFINITY;
        let mut exit = 1.0f32;
        for (origin, delta, low, high) in [
            (from.x, to.x - from.x, self.min.x, self.max.x),
            (from.y, to.y - from.y, self.min.y, self.max.y),
            (from.z, to.z - from.z, self.min.z, self.max.z),
        ] {
            if !origin.is_finite() || !delta.is_finite() || !low.is_finite() || !high.is_finite() {
                return true;
            }
            if delta.abs() <= f32::EPSILON {
                if origin < low || origin > high {
                    return false;
                }
                continue;
            }
            let inverse = 1.0 / delta;
            let (near, far) = if delta > 0.0 {
                ((low - origin) * inverse, (high - origin) * inverse)
            } else {
                ((high - origin) * inverse, (low - origin) * inverse)
            };
            if near > enter {
                enter = near;
            }
            exit = exit.min(far);
            if enter > exit {
                return false;
            }
        }
        enter.max(0.0) <= exit
    }
}

/// An ordered hierarchy over groups of collision targets. No shapes are copied.
///
/// Rebuild after changing or removing any entry of the indexed prefix. Appends
/// need no invalidation: [`Self::candidates`] includes the unindexed tail.
/// Logical removal flags do not change geometry; apply them at the call site.
#[derive(Debug, Clone, Default)]
pub struct TargetIndex {
    groups: Vec<Group>,
    len: usize,
}

impl TargetIndex {
    #[must_use]
    pub fn new(targets: &[Target]) -> Self {
        let mut index = Self::default();
        index.rebuild(targets);
        index
    }

    /// Drop the snapshot, retaining its allocation for the next tick.
    pub fn clear(&mut self) {
        self.groups.clear();
        self.len = 0;
    }

    /// Refit every group from current geometry, reusing the allocated storage.
    pub fn rebuild(&mut self, targets: &[Target]) {
        self.clear();
        self.len = targets.len();
        // Tiny lists cost less to walk; the iterator's tail handles them.
        if targets.len() > LEAF_TARGETS {
            self.build(targets, 0, targets.len());
        }
    }

    fn build(&mut self, targets: &[Target], start: usize, end: usize) -> usize {
        let slot = self.groups.len();
        self.groups.push(Group {
            min: Vector3::default(),
            max: Vector3::default(),
            start,
            end,
            escape: 0,
        });
        let (min, max) = if end - start <= LEAF_TARGETS {
            let mut min = targets[start].min;
            let mut max = targets[start].max;
            let mut valid = true;
            for target in &targets[start..end] {
                for (low, high) in [
                    (target.min.x, target.max.x),
                    (target.min.y, target.max.y),
                    (target.min.z, target.max.z),
                ] {
                    valid &= low.is_finite() && high.is_finite() && low <= high;
                }
                min.x = min.x.min(target.min.x);
                min.y = min.y.min(target.min.y);
                min.z = min.z.min(target.min.z);
                max.x = max.x.max(target.max.x);
                max.y = max.y.max(target.max.y);
                max.z = max.z.max(target.max.z);
            }
            if valid {
                (min, max)
            } else {
                (
                    Vector3 {
                        x: f32::NEG_INFINITY,
                        y: f32::NEG_INFINITY,
                        z: f32::NEG_INFINITY,
                    },
                    Vector3 {
                        x: f32::INFINITY,
                        y: f32::INFINITY,
                        z: f32::INFINITY,
                    },
                )
            }
        } else {
            let middle = start + (end - start) / 2;
            let left = self.build(targets, start, middle);
            let right = self.build(targets, middle, end);
            let a = &self.groups[left];
            let b = &self.groups[right];
            (
                Vector3 {
                    x: a.min.x.min(b.min.x),
                    y: a.min.y.min(b.min.y),
                    z: a.min.z.min(b.min.z),
                },
                Vector3 {
                    x: a.max.x.max(b.max.x),
                    y: a.max.y.max(b.max.y),
                    z: a.max.z.max(b.max.z),
                },
            )
        };
        let escape = self.groups.len();
        self.groups[slot] = Group {
            min,
            max,
            start,
            end,
            escape,
        };
        slot
    }

    /// Original indices of possibly intersected targets, strictly increasing.
    /// `current_len` may grow through append; shrinking safely falls back to all.
    pub fn candidates(&self, from: Vector3, to: Vector3, current_len: usize) -> Candidates<'_> {
        let use_groups = current_len >= self.len && !self.groups.is_empty();
        Candidates {
            index: self,
            from,
            to,
            group: if use_groups { 0 } else { self.groups.len() },
            leaf: 0..0,
            tail: if use_groups {
                self.len..current_len
            } else {
                0..current_len
            },
        }
    }
}

/// Allocation-free preorder traversal, followed by any newly appended targets.
pub struct Candidates<'a> {
    index: &'a TargetIndex,
    from: Vector3,
    to: Vector3,
    group: usize,
    leaf: std::ops::Range<usize>,
    tail: std::ops::Range<usize>,
}

impl Iterator for Candidates<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        loop {
            if let Some(slot) = self.leaf.next() {
                return Some(slot);
            }
            let Some(group) = self.index.groups.get(self.group) else {
                return self.tail.next();
            };
            if !group.may_meet(self.from, self.to) {
                self.group = group.escape;
            } else {
                self.group += 1;
                if group.end - group.start <= LEAF_TARGETS {
                    self.leaf = group.start..group.end;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
