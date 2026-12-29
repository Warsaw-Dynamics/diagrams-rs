/*************************************************************************
 * Copyright (c) 2011 AT&T Intellectual Property
 * All rights reserved. This program and the accompanying materials
 * are made available under the terms of the Eclipse Public License v2.0
 * which accompanies this distribution, and is available at
 * https://www.eclipse.org/org/documents/epl-2.0/EPL-2.0.html
 *
 * Contributors: Details at https://graphviz.org
 *************************************************************************/
use super::*;
use crate::graph::Agdesc;

/// Input of the network simplex: nodes with type and start rank, edges with tail, head, minlen and weight.
struct Problem {
    nodes: Vec<(i32, i32)>,
    edges: Vec<[i32; 4]>,
    balance: Balance,
    maxiter: i32,
    search_size: i32,
}

fn solve(problem: &Problem) -> (RankOutcome, Vec<i32>) {
    let mut gv = Gv::new();
    let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
    let nodes: Vec<NodeId> = problem
        .nodes
        .iter()
        .map(|_| gv.agnode(g, None).unwrap())
        .collect();
    for (i, &(node_type, rank)) in problem.nodes.iter().enumerate() {
        gv[nodes[i]].node_type = node_type as i8;
        gv[nodes[i]].rank = rank;
        gv[nodes[i]].next = nodes.get(i + 1).copied();
    }
    gv[g].nlist = nodes.first().copied();
    for &[tail, head, minlen, weight] in &problem.edges {
        let (tail, head) = (nodes[tail as usize], nodes[head as usize]);
        let e = gv.new_loose_edge(tail, head, 0).unwrap();
        gv[e].minlen = minlen;
        gv[e].weight = weight;
        gv[tail].out.push(e);
        gv[head].in_.push(e);
    }
    let outcome = rank2(
        &mut gv,
        g,
        problem.balance,
        problem.maxiter,
        problem.search_size,
    )
    .unwrap();
    (outcome, nodes.iter().map(|&n| gv[n].rank).collect())
}

fn problem(n: usize, edges: &[[i32; 4]], balance: Balance) -> Problem {
    Problem {
        nodes: vec![(0, 0); n],
        edges: edges.to_vec(),
        balance,
        maxiter: i32::MAX,
        search_size: -1,
    }
}

#[test]
fn should_pull_nodes_along_heavy_edges() {
    // given
    let edges = [
        [0, 1, 1, 1],
        [1, 2, 1, 1],
        [2, 3, 1, 1],
        [0, 4, 1, 1],
        [4, 3, 1, 8],
    ];
    // when
    let (outcome, ranks) = solve(&problem(5, &edges, Balance::None));
    // then
    assert_eq!(outcome, RankOutcome::Done);
    assert_eq!(ranks, [0, 1, 2, 3, 2]);
}

#[test]
fn should_move_free_nodes_to_less_crowded_ranks() {
    // given
    let edges = [
        [0, 1, 1, 1],
        [1, 2, 1, 1],
        [2, 3, 1, 1],
        [0, 4, 1, 1],
        [4, 3, 1, 1],
        [0, 5, 1, 1],
        [5, 3, 1, 1],
    ];
    // when
    let (_, ranks) = solve(&problem(6, &edges, Balance::TopBottom));
    // then
    assert_eq!(ranks, [0, 1, 2, 3, 2, 1]);
}

#[test]
fn should_report_a_graph_that_is_not_connected() {
    // given
    let edges = [[0, 1, 1, 1]];
    // when
    let (outcome, _) = solve(&problem(3, &edges, Balance::None));
    // then
    assert_eq!(outcome, RankOutcome::NotConnected);
}

#[test]
fn should_stop_when_cancelled() {
    // given
    let mut gv = Gv::new();
    let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
    let nodes = [(); 2].map(|()| gv.agnode(g, None).unwrap());
    gv[nodes[0]].next = Some(nodes[1]);
    gv[g].nlist = Some(nodes[0]);
    gv.set_cancel(Box::new(|| true));
    // when
    let result = rank2(&mut gv, g, Balance::None, i32::MAX, -1);
    // then
    assert_eq!(result, Err(GvError::Cancelled));
}

/// Compares with cases written by a C program that calls the original `rank2`. `GV_NS_CASES` names the file.
#[test]
#[ignore = "needs a file with reference values"]
fn should_match_the_original_on_generated_graphs() {
    // given
    let path = std::env::var("GV_NS_CASES").unwrap();
    let text = std::fs::read_to_string(path).unwrap();
    let lines: Vec<Vec<i32>> = text
        .lines()
        .map(|line| {
            line.split_whitespace()
                .map(|n| n.parse().unwrap())
                .collect()
        })
        .collect();
    // when
    let mut wrong = 0;
    for case in lines.chunks(4) {
        let balance = [Balance::None, Balance::TopBottom, Balance::LeftRight][case[0][2] as usize];
        let problem = Problem {
            nodes: case[1].chunks(2).map(|n| (n[0], n[1])).collect(),
            edges: case[2]
                .chunks(4)
                .map(|e| [e[0], e[1], e[2], e[3]])
                .collect(),
            balance,
            maxiter: case[0][3],
            search_size: case[0][4],
        };
        let (outcome, ranks) = solve(&problem);
        let expected = match case[3][0] {
            0 => outcome == RankOutcome::Done && ranks == case[3][1..],
            1 => outcome == RankOutcome::NotConnected,
            _ => outcome == RankOutcome::Broken,
        };
        wrong += usize::from(!expected);
    }
    // then
    assert_eq!(wrong, 0, "of {}", lines.len() / 4);
}

#[test]
fn should_fail_when_the_tree_has_a_cycle() {
    // given
    let mut gv = Gv::new();
    let g = gv.agopen("g", Agdesc::DIRECTED).unwrap();
    let nodes = [(); 3].map(|()| gv.agnode(g, None).unwrap());
    gv[g].nlist = Some(nodes[0]);
    for i in 0..nodes.len() {
        let (tail, head) = (nodes[i], nodes[(i + 1) % nodes.len()]);
        gv[tail].next = nodes.get(i + 1).copied();
        let e = gv.new_loose_edge(tail, head, 0).unwrap();
        gv[tail].out.push(e);
        gv[head].in_.push(e);
    }
    let mut net = Net::load(&mut gv, g).unwrap();
    for n in net.members() {
        net[n].tree_out = net[n].out.clone();
        net[n].tree_in = net[n].in_.clone();
    }
    let first = net.members().next().unwrap();
    // when
    let results = [
        dfs_range_init(&mut net, first),
        tree_adjust(&mut net, first, 1),
        dfs_cutval(&mut net, first),
    ];
    // then
    assert!(
        results
            .iter()
            .all(|result| matches!(result, Err(GvError::Failed(_)))),
        "{results:?}"
    );
}
