/// Positions of the closing marks of the inline reader, so a search is a lookup and not a scan.
pub(crate) struct ScanIndex {
    brackets: Vec<usize>,
    parentheses: Vec<usize>,
    markers: [Vec<usize>; 5],
    backticks: BacktickIndex,
}

impl ScanIndex {
    #[expect(
        clippy::excessive_nesting,
        reason = "The scanner tracks escaped characters and fixed marker kinds."
    )]
    pub(crate) fn new(text: &str) -> Self {
        let mut brackets = Vec::new();
        let mut parentheses = Vec::new();
        let mut markers = std::array::from_fn(|_| Vec::new());
        let mut escaped = false;
        for (index, character) in text.char_indices() {
            if escaped {
                escaped = false;
                continue;
            }
            if character == '\\' {
                escaped = true;
                continue;
            }
            match character {
                ']' => brackets.push(index),
                ')' => parentheses.push(index),
                _ => {}
            }
            match character {
                '*' => {
                    if text[index..].starts_with("***") {
                        markers[0].push(index);
                    }
                    if text[index..].starts_with("**") {
                        markers[1].push(index);
                    }
                    markers[2].push(index);
                }
                '_' => {
                    if text[index..].starts_with("__") {
                        markers[3].push(index);
                    }
                    markers[4].push(index);
                }
                _ => {}
            }
        }
        Self {
            brackets,
            parentheses,
            markers,
            backticks: BacktickIndex::new(text),
        }
    }

    pub(crate) fn find_unescaped(&self, start: usize, target: char) -> Option<usize> {
        let positions = match target {
            ']' => &self.brackets,
            ')' => &self.parentheses,
            _ => return None,
        };
        let index = positions
            .binary_search(&start)
            .unwrap_or_else(|position| position);
        positions.get(index).copied()
    }

    pub(crate) fn has_marker_after(&self, marker: &str, start: usize) -> bool {
        let slot = match marker {
            "***" => 0,
            "**" => 1,
            "*" => 2,
            "__" => 3,
            "_" => 4,
            _ => return false,
        };
        let positions = &self.markers[slot];
        let index = positions
            .binary_search(&start)
            .unwrap_or_else(|position| position);
        index < positions.len()
    }

    pub(crate) fn find_backtick(&self, start: usize, minimum_length: usize) -> Option<usize> {
        self.backticks.find(start, minimum_length)
    }
}

struct BacktickIndex {
    runs: Vec<(usize, usize)>,
    tree: Vec<usize>,
    size: usize,
}

impl BacktickIndex {
    #[expect(
        clippy::excessive_nesting,
        reason = "The scanner walks byte-aligned backtick runs."
    )]
    fn new(text: &str) -> Self {
        let mut runs = Vec::new();
        let mut index = 0;
        while index < text.len() {
            if text.as_bytes()[index] != b'`' {
                index += text[index..].chars().next().map_or(1, char::len_utf8);
                continue;
            }
            let start = index;
            while index < text.len() && text.as_bytes()[index] == b'`' {
                index += 1;
            }
            runs.push((start, index - start));
        }
        let size = runs.len().next_power_of_two().max(1);
        let mut tree = vec![0; size * 2];
        for (index, (_, length)) in runs.iter().enumerate() {
            tree[size + index] = *length;
        }
        for index in (1..size).rev() {
            tree[index] = tree[index * 2].max(tree[index * 2 + 1]);
        }
        Self { runs, tree, size }
    }

    fn find(&self, start: usize, minimum_length: usize) -> Option<usize> {
        let first = self
            .runs
            .binary_search_by_key(&start, |(position, _)| *position)
            .unwrap_or_else(|position| position);
        self.find_node(SearchRange {
            node: 1,
            left: 0,
            right: self.size,
            first,
            minimum_length,
        })
    }

    fn find_node(&self, range: SearchRange) -> Option<usize> {
        if range.right <= range.first || self.tree[range.node] < range.minimum_length {
            return None;
        }
        if range.right - range.left == 1 {
            return self.runs.get(range.left).map(|(position, _)| *position);
        }
        let middle = range.left.midpoint(range.right);
        self.find_node(SearchRange {
            node: range.node * 2,
            left: range.left,
            right: middle,
            first: range.first,
            minimum_length: range.minimum_length,
        })
        .or_else(|| {
            self.find_node(SearchRange {
                node: range.node * 2 + 1,
                left: middle,
                right: range.right,
                first: range.first,
                minimum_length: range.minimum_length,
            })
        })
    }
}

#[derive(Clone, Copy)]
struct SearchRange {
    node: usize,
    left: usize,
    right: usize,
    first: usize,
    minimum_length: usize,
}
