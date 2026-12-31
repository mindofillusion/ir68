//! Champ vers un but sur grille rectangulaire, sans allocation.
//! Un octet de sortie et un mot temporaire par case. Chaque case est
//! insérée une fois, même si plusieurs chemins ont le même coût.

pub const UP: u8 = 1;
pub const DOWN: u8 = 2;
pub const LEFT: u8 = 4;
pub const RIGHT: u8 = 8;
pub const NONE: u8 = 0;

/// Renvoie le nombre de cases accessibles, but compris. La direction du
/// but et des cases inaccessibles vaut NONE. Les voisins sont visités
/// dans l'ordre haut, bas, gauche, droite. Le prédicat doit rester stable.
/// Si les dimensions, le but ou la file sont invalides, renvoie None en
/// préservant la sortie. La hauteur se déduit de out.len() / width.
pub fn field(
    width: usize,
    goal: usize,
    out: &mut [u8],
    queue: &mut [u16],
    passable: impl Fn(usize) -> bool,
) -> Option<usize> {
    let n = out.len();
    if width == 0 || n > 65536 || n % width != 0 || goal >= n
        || queue.len() < n || !passable(goal)
    {
        return None;
    }
    out.fill(NONE);
    out[goal] = 16;
    queue[0] = goal as u16;
    let (mut head, mut tail) = (0, 1);
    while head < tail {
        let i = queue[head] as usize;
        head += 1;
        let mut visit = |j: usize, dir| {
            if out[j] == NONE && passable(j) {
                out[j] = dir;
                queue[tail] = j as u16;
                tail += 1;
            }
        };
        if i >= width { visit(i - width, DOWN); }
        if i + width < n { visit(i + width, UP); }
        let x = i % width;
        if x != 0 { visit(i - 1, RIGHT); }
        if x + 1 != width { visit(i + 1, LEFT); }
    }
    out[goal] = NONE;
    Some(tail)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edges_and_ties() {
        let mut out = [0; 9];
        let mut q = [0; 9];
        assert_eq!(field(3, 4, &mut out, &mut q, |_| true), Some(9));
        assert_eq!(out, [RIGHT, DOWN, LEFT, RIGHT, NONE, LEFT, RIGHT, UP, LEFT]);
        assert_eq!(field(3, 2, &mut out, &mut q, |i| i != 1 && i != 4 && i != 7), Some(3));
        assert_eq!(out, [0,0,0,0,0,UP,0,0,UP]);
        assert_eq!(field(1, 0, &mut out, &mut q, |_| true), Some(9));
        assert_eq!(&out[1..], &[UP; 8]);
    }

    #[test]
    fn invalid_keeps_output() {
        let mut out = [9; 6];
        let mut q = [0; 6];
        for (w, g, len) in [(0,0,6),(4,0,6),(3,6,6),(3,0,5),(3,1,6)] {
            assert_eq!(field(w, g, &mut out, &mut q[..len], |i| i != 1), None);
            assert_eq!(out, [9; 6]);
        }
    }

    #[test]
    fn all_three_by_three_maps() {
        // Référence indépendante par relaxation des distances.
        for mask in 0..512 {
            for goal in 0..9 {
                let open = |i: usize| mask & (1 << i) == 0;
                if !open(goal) { continue; }
                let mut dist = [99; 9];
                dist[goal] = 0;
                for _ in 0..8 {
                    for i in 0usize..9 {
                        if !open(i) { continue; }
                        for j in 0usize..9 {
                            if (i / 3).abs_diff(j / 3) + (i % 3).abs_diff(j % 3) == 1 {
                                dist[i] = dist[i].min(1 + dist[j]);
                            }
                        }
                    }
                }
                let mut out = [0; 9];
                let count = field(3, goal, &mut out, &mut [0; 9], open);
                assert_eq!(count, Some(dist.iter().filter(|&&d| d < 99).count()));
                for i in 0..9 {
                    if dist[i] == 99 || i == goal {
                        assert_eq!(out[i], NONE);
                        continue;
                    }
                    let j = match out[i] {
                        UP => i - 3, DOWN => i + 3,
                        LEFT if i % 3 != 0 => i - 1,
                        RIGHT if i % 3 != 2 => i + 1,
                        _ => panic!("direction invalide"),
                    };
                    assert_eq!(dist[i], 1 + dist[j]);
                }
            }
        }
    }

    #[test]
    fn full_grid() {
        let mut out = [0; 1024];
        let mut q = [0; 1024];
        assert_eq!(field(32, 0, &mut out, &mut q, |_| true), Some(1024));
        for i in 1..1024 {
            assert!(out[i] == UP && i >= 32 || out[i] == LEFT && i % 32 != 0);
        }
    }
}
