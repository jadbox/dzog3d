//! Compact runtime adjacency for rooms/portals.
//!
//! `petgraph` is an offline/tooling dependency; the frame loop uses this stable
//! ID-indexed vector adjacency. Higher-dimensional cells and incidences live in
//! [`crate::hodge`].

/// Symmetric adjacency over stable `usize` labels.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Adjacency {
    edges: Vec<Vec<usize>>,
}

impl Adjacency {
    pub fn new(nodes: usize) -> Self {
        Self {
            edges: vec![Vec::new(); nodes],
        }
    }

    pub fn len(&self) -> usize {
        self.edges.len()
    }

    pub fn is_empty(&self) -> bool {
        self.edges.is_empty()
    }

    pub fn add_edge(&mut self, a: usize, b: usize) -> Result<(), String> {
        if a >= self.edges.len() || b >= self.edges.len() {
            return Err(format!("edge ({a},{b}) outside {} nodes", self.edges.len()));
        }
        if a == b {
            return Ok(());
        }
        if !self.edges[a].contains(&b) {
            self.edges[a].push(b);
        }
        if !self.edges[b].contains(&a) {
            self.edges[b].push(a);
        }
        Ok(())
    }

    pub fn neighbors(&self, node: usize) -> Option<&[usize]> {
        self.edges.get(node).map(Vec::as_slice)
    }

    /// BFS order from `start`.
    pub fn bfs(&self, start: usize) -> Result<Vec<usize>, String> {
        if start >= self.edges.len() {
            return Err(format!("start {start} outside {}", self.edges.len()));
        }
        let mut seen = vec![false; self.edges.len()];
        let mut queue = std::collections::VecDeque::from([start]);
        seen[start] = true;
        let mut order = Vec::new();
        while let Some(node) = queue.pop_front() {
            order.push(node);
            for &next in &self.edges[node] {
                if !seen[next] {
                    seen[next] = true;
                    queue.push_back(next);
                }
            }
        }
        Ok(order)
    }

    /// Connected components as node groups.
    pub fn components(&self) -> Vec<Vec<usize>> {
        let mut seen = vec![false; self.edges.len()];
        let mut out = Vec::new();
        for start in 0..self.edges.len() {
            if seen[start] {
                continue;
            }
            let mut queue = std::collections::VecDeque::from([start]);
            seen[start] = true;
            let mut component = Vec::new();
            while let Some(node) = queue.pop_front() {
                component.push(node);
                for &next in &self.edges[node] {
                    if !seen[next] {
                        seen[next] = true;
                        queue.push_back(next);
                    }
                }
            }
            component.sort_unstable();
            out.push(component);
        }
        out
    }

    pub fn component_count(&self) -> usize {
        self.components().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn components_and_bfs() {
        let mut graph = Adjacency::new(5);
        graph.add_edge(0, 1).unwrap();
        graph.add_edge(1, 2).unwrap();
        graph.add_edge(3, 4).unwrap();
        assert_eq!(graph.component_count(), 2);
        assert_eq!(graph.components(), vec![vec![0, 1, 2], vec![3, 4]]);
        assert_eq!(graph.bfs(0).unwrap(), vec![0, 1, 2]);
    }

    #[test]
    fn duplicate_edges_are_idempotent() {
        let mut graph = Adjacency::new(2);
        graph.add_edge(0, 1).unwrap();
        graph.add_edge(1, 0).unwrap();
        assert_eq!(graph.neighbors(0).unwrap(), &[1]);
        assert_eq!(graph.neighbors(1).unwrap(), &[0]);
    }

    #[test]
    fn invalid_edge_is_refused() {
        let mut graph = Adjacency::new(2);
        assert!(graph.add_edge(0, 2).is_err());
    }
}
