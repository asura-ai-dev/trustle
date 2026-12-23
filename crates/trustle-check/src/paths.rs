use super::*;

// Only presentation previews use these bounds. Verification keeps its own limits.
const MAX_POSITIONS: usize = 2048;
const MAX_MOVES: usize = 24;

/// Shortest witnesses for distinct goals, then other endings and returns.
/// Indices, unlike event names, identify the exact enabled branch.
pub fn representative_paths(m: &SpecIr) -> Vec<(String, Vec<usize>)> {
    localized_paths(m)
        .into_iter()
        .map(|(ja, _, edges)| (ja, edges))
        .collect()
}

/// Both labels refer to the same witness. Only generated names are translated.
pub fn localized_paths(m: &SpecIr) -> Vec<(String, String, Vec<usize>)> {
    let destination = |id: &str| {
        let label = m.state_label(id);
        (format!("{label}まで"), format!("To {label}"))
    };
    let mut nodes = vec![Node {
        pos: Position::new(m),
        prev: None,
        depth: 0,
    }];
    let mut seen = HashSet::from([nodes[0].pos.clone()]);
    let mut goals = HashSet::new();
    let mut endings = HashSet::new();
    let mut routes = Vec::new();
    let mut terminals = Vec::new();
    let mut returns = Vec::new();
    let mut i = 0;
    while i < nodes.len() {
        let n = &nodes[i];
        let depth = n.depth;
        let pos = n.pos.clone();
        let mut goal = None;
        for rule in &m.reachables {
            if pos.test(&rule.expr) && goals.insert(&rule.id) {
                goal.get_or_insert(&rule.label);
            }
        }
        if depth > 0 {
            if let Some(label) = goal {
                routes.push(((label.clone(), label.clone()), i, None));
                if routes.len() == 3 {
                    break;
                }
            } else if terminals.len() < 3
                && m.states.iter().any(|s| s.terminal && s.id == pos.state)
                && endings.insert(pos.state.clone())
            {
                terminals.push((destination(&pos.state), i, None));
            }
        }
        if depth < MAX_MOVES && nodes.len() < MAX_POSITIONS {
            for (idx, t) in pos.enabled(m) {
                let Ok(next) = pos.apply(m, t) else { continue };
                if seen.contains(&next) {
                    // Keep a closing edge even though we never enqueue a position twice.
                    if returns.len() < 3 && !returns.iter().any(|&(_, _, edge)| edge == Some(idx)) {
                        returns.push(((t.label.clone(), t.label.clone()), i, Some(idx)));
                    }
                } else {
                    seen.insert(next.clone());
                    nodes.push(Node {
                        pos: next,
                        prev: Some((i, idx)),
                        depth: depth + 1,
                    });
                    if nodes.len() == MAX_POSITIONS {
                        break;
                    }
                }
            }
        }
        i += 1;
    }
    routes.extend(terminals);
    routes.extend(returns);
    if routes.is_empty() && nodes.len() > 1 {
        let end = nodes.len() - 1;
        routes.push((destination(&nodes[end].pos.state), end, None));
    }
    routes
        .into_iter()
        .take(3)
        .map(|((ja, en), mut i, last)| {
            let mut path: Vec<_> = last.into_iter().collect();
            while let Some((prev, idx)) = nodes[i].prev {
                path.push(idx);
                i = prev;
            }
            path.reverse();
            (ja, en, path)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_route_stops_at_preview_limit() {
        let m = parse(
            r#"model demo "検査"
states { a "開始", b "完了" }
initial a
terminal b
var n: int(0..901) = 0 "回数"
on step "進む" from a when n < 901 -> a do n = n + 1
on end "終える" from a when n == 901 -> b
reachable done "完了する": state == b"#,
        )
        .unwrap();
        let paths = representative_paths(&m);
        assert_eq!(paths[0].1, vec![0; MAX_MOVES]);
    }

    #[test]
    fn distinct_witnesses_respect_guards_updates_and_loops() {
        let m = parse(
            r#"model demo "検査"
states { a "開始", b "完了", c "中止" }
initial a
terminal b
terminal c
var n: int(0..2) = 0 "回数"
on try "試す" from a when n < 2 -> a do n = n + 1
on finish "終える" from a when n == 2 -> b
on finish "やめる" from a when n == 1 -> c
on retry "戻る" from a when n == 1 -> a do n = 0
invariant ok "上限": n <= 2
reachable done "完了する": state == b
reachable same "二回で完了": state == b && n == 2"#,
        )
        .unwrap();
        let paths = representative_paths(&m);
        assert_eq!(paths.len(), 3);
        assert_eq!(paths[0].1, [0, 0, 1]);
        let mut unique = HashSet::new();
        for (_, path) in paths {
            let mut pos = Position::new(&m);
            for &idx in &path {
                let (_, t) = pos.enabled(&m).find(|(i, _)| *i == idx).unwrap();
                pos = pos.apply(&m, t).unwrap();
            }
            assert!(unique.insert(path));
        }
    }
}
