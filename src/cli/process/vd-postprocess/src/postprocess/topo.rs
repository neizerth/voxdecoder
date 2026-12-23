//! Stable topological sort for recipe graphs.

use std::collections::{HashMap, HashSet, VecDeque};

use super::recipe::GraphNode;
use super::PostprocessError;

pub(super) fn topo_sort_nodes(graph: &[GraphNode]) -> Result<Vec<&GraphNode>, PostprocessError> {
    let id_set: HashSet<&str> = graph.iter().map(|n| n.id.as_str()).collect();
    let mut indeg: HashMap<&str, usize> = HashMap::new();
    let mut adj: HashMap<&str, Vec<&str>> = HashMap::new();
    for n in graph {
        indeg.entry(n.id.as_str()).or_insert(0);
        for dep in &n.needs {
            if !id_set.contains(dep.as_str()) {
                return Err(PostprocessError::Usage(format!(
                    "unknown needs '{dep}' on node '{}'",
                    n.id
                )));
            }
            *indeg.entry(n.id.as_str()).or_insert(0) += 1;
            adj.entry(dep.as_str()).or_default().push(n.id.as_str());
        }
    }
    let mut q: VecDeque<&str> = indeg
        .iter()
        .filter(|(_, d)| **d == 0)
        .map(|(k, _)| *k)
        .collect();
    let order_index: HashMap<&str, usize> = graph
        .iter()
        .enumerate()
        .map(|(i, n)| (n.id.as_str(), i))
        .collect();
    let mut q_vec: Vec<&str> = std::mem::take(&mut q).into_iter().collect();
    q_vec.sort_by_key(|id| order_index.get(id).copied().unwrap_or(0));
    q.extend(q_vec);

    let mut out = Vec::with_capacity(graph.len());
    let by_id: HashMap<&str, &GraphNode> = graph.iter().map(|n| (n.id.as_str(), n)).collect();
    while let Some(id) = q.pop_front() {
        let Some(node) = by_id.get(id) else {
            return Err(PostprocessError::Usage(format!(
                "topo sort missing node '{id}'"
            )));
        };
        out.push(*node);
        if let Some(nexts) = adj.get(id) {
            let mut ready = Vec::new();
            for n in nexts {
                if let Some(d) = indeg.get_mut(n) {
                    *d -= 1;
                    if *d == 0 {
                        ready.push(*n);
                    }
                }
            }
            ready.sort_by_key(|id| order_index.get(id).copied().unwrap_or(0));
            q.extend(ready);
        }
    }
    if out.len() != graph.len() {
        return Err(PostprocessError::Usage("recipe graph has a cycle".into()));
    }
    Ok(out)
}
