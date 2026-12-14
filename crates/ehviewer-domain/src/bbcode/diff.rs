// Copyright 2021 Peter Trifanov.
// Copyright 2009-2017 java-diff-utils.
// SPDX-License-Identifier: Apache-2.0
//! Bounded Myers-diff edit classification over characters.
//!
//! The classifier follows a fixed Myers path and tie-breaking order, so equal
//! texts always yield the same positions. The search stops after
//! `MAX_WORK` comparisons or `MAX_NODES` path nodes, which keeps the cost of
//! heavily different texts bounded; an exhausted search keeps the new text.

use super::TextEdit;

const NONE: usize = usize::MAX;
const MAX_WORK: usize = 1_000_000;
const MAX_NODES: usize = 100_000;

#[derive(Clone, Debug, Eq, PartialEq)]
/// How the incoming text relates to the original text.
pub enum EditPlan {
    /// The texts are equal: reuse the original.
    Original,
    /// Keep the incoming text for complex or replacement edits, or when the
    /// bounded search is exhausted.
    Target,
    /// Apply one insertion or deletion, retaining the original text outside it.
    Splice(TextEdit),
}

struct Node {
    i: isize,
    j: isize,
    snake: bool,
    bootstrap: bool,
    previous: Option<usize>,
}
struct Arena {
    nodes: Vec<Node>,
    limit: usize,
}
impl Arena {
    fn push(
        &mut self,
        i: isize,
        j: isize,
        snake: bool,
        bootstrap: bool,
        previous: Option<usize>,
    ) -> Option<usize> {
        if self.nodes.len() >= self.limit {
            return None;
        }
        let previous = if snake {
            previous
        } else {
            previous.and_then(|n| self.previous_snake(n))
        };
        let index = self.nodes.len();
        self.nodes.push(Node {
            i,
            j,
            snake,
            bootstrap,
            previous,
        });
        Some(index)
    }
    fn previous_snake(&self, mut index: usize) -> Option<usize> {
        loop {
            let node = &self.nodes[index];
            if node.bootstrap {
                return None;
            }
            if !node.snake
                && let Some(prev) = node.previous
            {
                index = prev;
                continue;
            }
            return Some(index);
        }
    }
}

/// Classifies the change from `source` to `target`; edit positions are byte
/// offsets into the texts.
pub(super) fn classify(source: &str, target: &str) -> EditPlan {
    if source == target {
        return EditPlan::Original;
    }
    let (source_chars, source_offsets) = decompose(source);
    let (target_chars, target_offsets) = decompose(target);
    match bounded(&source_chars, &target_chars, MAX_WORK, MAX_NODES) {
        Outcome::Original => EditPlan::Original,
        Outcome::Target => EditPlan::Target,
        Outcome::Splice([source_start, source_end, target_start, target_end]) => {
            EditPlan::Splice(TextEdit {
                source_start: source_offsets[source_start],
                source_end: source_offsets[source_end],
                target_start: target_offsets[target_start],
                target_end: target_offsets[target_end],
            })
        }
    }
}

/// Characters of `text` and the byte offset of each character boundary.
fn decompose(text: &str) -> (Vec<char>, Vec<usize>) {
    let mut offsets: Vec<usize> = text.char_indices().map(|(offset, _)| offset).collect();
    let chars = text.chars().collect();
    offsets.push(text.len());
    (chars, offsets)
}

enum Outcome {
    Original,
    Target,
    /// Source start/end and target start/end, in characters.
    Splice([usize; 4]),
}

fn bounded(source: &[char], target: &[char], mut work: usize, max_nodes: usize) -> Outcome {
    if source == target {
        return Outcome::Original;
    }
    let source_size = isize::try_from(source.len()).expect("text length fits isize");
    let target_size = isize::try_from(target.len()).expect("text length fits isize");
    let max = source_size + target_size + 1;
    let middle = max;
    let mut diagonal = vec![NONE; usize::try_from(1 + 2 * max).expect("bounded diagonal")];
    let mut arena = Arena {
        nodes: Vec::new(),
        limit: max_nodes,
    };
    let Some(seed) = arena.push(0, -1, true, true, None) else {
        return Outcome::Target;
    };
    diagonal[usize::try_from(middle + 1).unwrap()] = seed;
    for d in 0..max {
        for k in (-d..=d).step_by(2) {
            if work == 0 {
                return Outcome::Target;
            }
            work -= 1;
            let index = usize::try_from(middle + k).unwrap();
            let plus = diagonal[index + 1];
            let minus = diagonal[index - 1];
            let previous = if k == -d || (k != d && arena.nodes[minus].i < arena.nodes[plus].i) {
                plus
            } else {
                minus
            };
            let mut i = arena.nodes[previous].i + isize::from(previous == minus);
            let mut j = i - k;
            diagonal[index - 1] = NONE;
            let Some(mut node) = arena.push(i, j, false, false, Some(previous)) else {
                return Outcome::Target;
            };
            let start = i;
            while i < source_size && j < target_size {
                if work == 0 {
                    return Outcome::Target;
                }
                work -= 1;
                if source[usize::try_from(i).unwrap()] != target[usize::try_from(j).unwrap()] {
                    break;
                }
                i += 1;
                j += 1;
            }
            if i != start {
                let Some(snake) = arena.push(i, j, true, false, Some(node)) else {
                    return Outcome::Target;
                };
                node = snake;
            }
            diagonal[index] = node;
            if i >= source_size && j >= target_size {
                return revision(&arena, node);
            }
        }
        diagonal[usize::try_from(middle + d - 1).unwrap()] = NONE;
    }
    Outcome::Target
}

fn revision(arena: &Arena, finish: usize) -> Outcome {
    let mut cursor = if arena.nodes[finish].snake {
        arena.nodes[finish].previous
    } else {
        Some(finish)
    };
    let mut edit = None;
    while let Some(index) = cursor {
        let node = &arena.nodes[index];
        let Some(previous) = node.previous else {
            break;
        };
        let anchor = &arena.nodes[previous];
        if anchor.j < 0 {
            break;
        }
        if edit.is_some() || node.snake || (node.i != anchor.i && node.j != anchor.j) {
            return Outcome::Target;
        }
        edit = Some([
            usize::try_from(anchor.i).unwrap(),
            usize::try_from(node.i).unwrap(),
            usize::try_from(anchor.j).unwrap(),
            usize::try_from(node.j).unwrap(),
        ]);
        cursor = if anchor.snake {
            anchor.previous
        } else {
            Some(previous)
        };
    }
    edit.map_or(Outcome::Original, Outcome::Splice)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn text(codepoints: &str) -> String {
        codepoints
            .split(' ')
            .filter(|c| !c.is_empty())
            .map(|c| char::from_u32(u32::from_str_radix(c, 16).unwrap()).unwrap())
            .collect()
    }
    #[test]
    fn diff_positions_are_exact_including_astral_characters_and_repetitions() {
        for line in include_str!("test_data/diff_cases.tsv").lines() {
            let fields = line.split('\t').collect::<Vec<_>>();
            let actual = classify(&text(fields[0]), &text(fields[1]));
            let expected = match fields[2] {
                "O" => EditPlan::Original,
                "S" => EditPlan::Splice(TextEdit {
                    source_start: fields[3].parse().unwrap(),
                    source_end: fields[4].parse().unwrap(),
                    target_start: fields[5].parse().unwrap(),
                    target_end: fields[6].parse().unwrap(),
                }),
                _ => EditPlan::Target,
            };
            assert_eq!(actual, expected, "{line}");
        }
    }
    #[test]
    fn resource_exhaustion_returns_target_not_a_partial_edit() {
        for (work, nodes) in [(0, 1), (100, 0), (100, 1), (100, 2), (1, 100)] {
            assert!(matches!(
                bounded(&['a', 'b', 'c'], &['d', 'e', 'f'], work, nodes),
                Outcome::Target
            ));
        }
        assert!(matches!(bounded(&['a'], &['a'], 0, 0), Outcome::Original));
        let arena = Arena {
            nodes: vec![
                Node {
                    i: 0,
                    j: 0,
                    snake: false,
                    bootstrap: false,
                    previous: None,
                },
                Node {
                    i: 1,
                    j: 0,
                    snake: false,
                    bootstrap: false,
                    previous: Some(0),
                },
            ],
            limit: 2,
        };
        assert_eq!(arena.previous_snake(1), Some(0));
    }
}
