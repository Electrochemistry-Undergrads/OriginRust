//! UpSet plot counts (T403, Origin 2027's UpSet plot; Argos's own rules, not measured): rows of membership flags,
//! one flag per set, become the size of each set and the size of each intersection.
//!
//! - An intersection is an exact pattern of membership: a row in sets A and B only counts for "A and B", not for
//!   "A" (the exclusive counts of UpSet plots). Rows in no set are left out.
//! - Intersections are sorted by size, largest first; equal sizes by the number of sets they join, fewest first,
//!   then by their sets in set order. At most [`MAX_INTERSECTIONS`] are kept (the largest).
//! - A set's size is the number of its rows, whatever other sets they are in.

/// The most intersections an UpSet plot shows.
pub const MAX_INTERSECTIONS: usize = 40;

/// How the intersections shown are ordered (T507). Which are shown does not depend on it: the largest ones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum UpSetSort {
    /// By size, largest first (then fewer sets first, then set order).
    #[default]
    Size,
    /// By the number of sets joined, fewest first (then by size, largest first).
    Degree,
    /// By their sets in set order (every intersection with the first set first).
    Sets,
}

/// One intersection: which sets (by index) and how many rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intersection {
    pub sets: Vec<usize>,
    pub count: usize,
}

/// The membership rows of lists (T403): `lists[set]` names the members of a set, in any order and length. One row
/// per distinct name, in order of first appearance, with true for each set whose list holds it. Names are compared
/// as written after trimming (capitals count); empty names are left out; a name twice in one list counts once.
pub fn members_of_lists(lists: &[Vec<String>]) -> Vec<Vec<bool>> {
    let mut rows: Vec<Vec<bool>> = Vec::new();
    let mut index: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (set, list) in lists.iter().enumerate() {
        for name in list {
            let name = name.trim();
            if name.is_empty() {
                continue;
            }
            let row = *index.entry(name).or_insert_with(|| {
                rows.push(vec![false; lists.len()]);
                rows.len() - 1
            });
            rows[row][set] = true;
        }
    }
    rows
}

/// The counts of an UpSet plot.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct UpSet {
    pub set_sizes: Vec<usize>,
    pub intersections: Vec<Intersection>,
    /// The intersections left out beyond [`MAX_INTERSECTIONS`].
    pub dropped: usize,
}

/// Counts the rows of `members` (`members[row][set]`) for `sets` sets; a row shorter than `sets` is not in the
/// sets it lacks.
pub fn count(members: &[Vec<bool>], sets: usize) -> UpSet {
    count_with(members, sets, UpSetSort::Size, MAX_INTERSECTIONS)
}

/// [`count`] keeping the `limit` largest intersections (1 to [`MAX_INTERSECTIONS`]; 0 for the most) in the order of
/// `sort` (T507).
pub fn count_with(members: &[Vec<bool>], sets: usize, sort: UpSetSort, limit: usize) -> UpSet {
    let mut set_sizes = vec![0; sets];
    let mut found: Vec<Intersection> = Vec::new();
    for row in members {
        let pattern: Vec<usize> = (0..sets).filter(|&s| row.get(s).copied().unwrap_or(false)).collect();
        if pattern.is_empty() {
            continue;
        }
        for &s in &pattern {
            set_sizes[s] += 1;
        }
        match found.iter_mut().find(|i| i.sets == pattern) {
            Some(i) => i.count += 1,
            None => found.push(Intersection { sets: pattern, count: 1 }),
        }
    }
    found.sort_by(|a, b| b.count.cmp(&a.count).then(a.sets.len().cmp(&b.sets.len())).then(a.sets.cmp(&b.sets)));
    let keep = if limit == 0 { MAX_INTERSECTIONS } else { limit.min(MAX_INTERSECTIONS) };
    let dropped = found.len().saturating_sub(keep);
    found.truncate(keep);
    match sort {
        UpSetSort::Size => {}
        UpSetSort::Degree => found.sort_by(|a, b| a.sets.len().cmp(&b.sets.len()).then(b.count.cmp(&a.count))),
        UpSetSort::Sets => found.sort_by(|a, b| a.sets.cmp(&b.sets)),
    }
    UpSet { set_sizes, intersections: found, dropped }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn intersections_are_limited_by_size_and_ordered_as_asked() {
        // T507: A only x3, A+B x2, B only x1, A+B+C x4.
        let m = rows(&[
            &[1, 0, 0],
            &[1, 0, 0],
            &[1, 0, 0],
            &[1, 1, 0],
            &[1, 1, 0],
            &[0, 1, 0],
            &[1, 1, 1],
            &[1, 1, 1],
            &[1, 1, 1],
            &[1, 1, 1],
        ]);
        let sets = |u: &UpSet| u.intersections.iter().map(|i| i.sets.clone()).collect::<Vec<_>>();
        assert_eq!(sets(&count(&m, 3)), [vec![0, 1, 2], vec![0], vec![0, 1], vec![1]]);
        let by_degree = count_with(&m, 3, UpSetSort::Degree, 0);
        assert_eq!(sets(&by_degree), [vec![0], vec![1], vec![0, 1], vec![0, 1, 2]]);
        let by_sets = count_with(&m, 3, UpSetSort::Sets, 0);
        assert_eq!(sets(&by_sets), [vec![0], vec![0, 1], vec![0, 1, 2], vec![1]]);
        // The two largest, then in set order.
        let two = count_with(&m, 3, UpSetSort::Sets, 2);
        assert_eq!((sets(&two), two.dropped), (vec![vec![0], vec![0, 1, 2]], 2));
    }

    fn rows(v: &[&[u8]]) -> Vec<Vec<bool>> {
        v.iter().map(|r| r.iter().map(|&x| x != 0).collect()).collect()
    }

    #[test]
    fn exclusive_intersections_sorted_by_size() {
        let m = rows(&[&[1, 0, 0], &[1, 1, 0], &[1, 1, 0], &[0, 1, 0], &[0, 0, 0], &[1, 1, 1], &[0, 0, 1], &[1, 0, 0]]);
        let u = count(&m, 3);
        assert_eq!(u.set_sizes, [5, 4, 2]);
        let got: Vec<(Vec<usize>, usize)> = u.intersections.iter().map(|i| (i.sets.clone(), i.count)).collect();
        assert_eq!(got, [(vec![0], 2), (vec![0, 1], 2), (vec![1], 1), (vec![2], 1), (vec![0, 1, 2], 1)]);
        assert_eq!(u.dropped, 0);
        // Every row in a set is counted once among the intersections.
        assert_eq!(u.intersections.iter().map(|i| i.count).sum::<usize>(), 7);
    }

    #[test]
    fn short_rows_and_many_patterns() {
        let u = count(&rows(&[&[1], &[0, 1, 1]]), 3);
        assert_eq!(u.set_sizes, [1, 1, 1]);
        assert_eq!(u.intersections.len(), 2);
        // 6 sets give up to 63 patterns: only the largest 40 are kept.
        let all: Vec<Vec<bool>> = (1u32..64).map(|p| (0..6).map(|s| p >> s & 1 == 1).collect()).collect();
        let u = count(&all, 6);
        assert_eq!((u.intersections.len(), u.dropped), (MAX_INTERSECTIONS, 23));
        assert!(u.intersections[0].sets.len() == 1, "ties: fewest sets first");
        assert!(count(&[], 2).intersections.is_empty());
    }

    #[test]
    fn lists_of_members_count_like_the_flag_table_of_the_same_sets() {
        // T403: A = a, b, c, d; B = b, c, e; C = c, f. Sizes 4, 3, 2; only A 2 (a, d), A and B 1 (b), all three 1 (c),
        // only B 1 (e), only C 1 (f), as set arithmetic by hand.
        let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<String>>();
        let lists = vec![names(&["a", "b", "c", "d"]), names(&["b", "c", "e"]), names(&["c", "f"])];
        let rows = members_of_lists(&lists);
        let u = count(&rows, 3);
        assert_eq!(u.set_sizes, vec![4, 3, 2]);
        let got: Vec<(Vec<usize>, usize)> = u.intersections.iter().map(|i| (i.sets.clone(), i.count)).collect();
        let want = vec![(vec![0], 2), (vec![1], 1), (vec![2], 1), (vec![0, 1], 1), (vec![0, 1, 2], 1)];
        assert_eq!(got, want);
        // A blank around a name, and a second 'b' in A, change nothing.
        let padded = vec![names(&[" a", "b ", "c", "d", "b"]), names(&["b", "c", "e"]), names(&["c", "f"])];
        assert_eq!(count(&members_of_lists(&padded), 3), u);
        // Capitals count: 'B' is not 'b'.
        let capital = vec![names(&["B"]), names(&["b"])];
        assert_eq!(members_of_lists(&capital), vec![vec![true, false], vec![false, true]]);
        // Empty names are left out.
        assert!(members_of_lists(&[names(&["", "  "])]).is_empty());
    }
}
