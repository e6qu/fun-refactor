use super::{fnv, mix, Candidate};
use crate::span::Span;
use std::collections::HashMap;

pub(super) struct Item {
    pub hash: u64,
    pub tokens: usize,
    pub span: Span,
    pub statement: bool,
}

pub(super) struct Run {
    pub file_index: usize,
    pub depth: usize,
    pub floor: usize,
    pub items: Vec<Item>,
}

#[derive(Clone, Copy)]
struct Window {
    run: usize,
    from: usize,
    to: usize,
}

type Grown = (Vec<Window>, u64, usize);

pub(super) fn is_statement(kind: &str) -> bool {
    const ENDINGS: [&str; 4] = ["_statement", "_declaration", "_definition", "_item"];
    ENDINGS.iter().any(|ending| kind.ends_with(ending))
}

fn step(run: &Run, after: usize, limit: usize) -> Option<(usize, u64, usize)> {
    let mut hash = fnv(b"step");
    let mut tokens = 0;
    for at in after + 1..limit.min(run.items.len()) {
        let item = &run.items[at];
        hash = mix(hash, item.hash);
        tokens += item.tokens;
        if item.statement {
            return Some((at, hash, tokens));
        }
    }
    None
}

fn seed(run: &Run, from: usize) -> Option<(usize, u64, usize)> {
    let first = &run.items[from];
    let mut hash = mix(fnv(b"run"), first.hash);
    let mut tokens = first.tokens;
    let mut to = from;
    loop {
        let (at, stepped, more) = step(run, to, usize::MAX)?;
        hash = mix(hash, stepped);
        tokens += more;
        to = at;
        if tokens >= run.floor {
            return Some((to, hash, tokens));
        }
    }
}

fn before(run: &Run, from: usize) -> Option<u64> {
    let earlier = run.items[..from].iter().rposition(|item| item.statement)?;
    let hashes = run.items[earlier..from].iter().map(|item| item.hash);
    Some(hashes.fold(fnv(b"before"), mix))
}

fn apart(members: Vec<Window>) -> Vec<Window> {
    let mut kept: Vec<Window> = Vec::new();
    for member in members {
        let clear = kept
            .last()
            .is_none_or(|last| last.run != member.run || last.to < member.from);
        if clear {
            kept.push(member);
        }
    }
    kept
}

fn grow(runs: &[Run], start: Grown, out: &mut Vec<Candidate>) {
    let mut pending = vec![start];
    while let Some((mut members, mut hash, mut tokens)) = pending.pop() {
        loop {
            let steps: Vec<Option<(usize, u64, usize)>> = members
                .iter()
                .enumerate()
                .map(|(at, member)| {
                    let limit = match members.get(at + 1) {
                        Some(next) if next.run == member.run => next.from,
                        _ => usize::MAX,
                    };
                    step(&runs[member.run], member.to, limit)
                })
                .collect();
            let key = |stepped: &Option<(usize, u64, usize)>| stepped.map(|(_, hash, _)| hash);
            let together = steps[0].filter(|_| steps.iter().all(|s| key(s) == key(&steps[0])));
            if let Some((_, stepped, more)) = together {
                for (member, moved) in members.iter_mut().zip(&steps) {
                    member.to = (*moved).expect("every member steps").0;
                }
                hash = mix(hash, stepped);
                tokens += more;
                continue;
            }
            for member in &members {
                let run = &runs[member.run];
                let span = Span::new(
                    run.items[member.from].span.start,
                    run.items[member.to].span.end,
                );
                out.push(Candidate {
                    hash,
                    file_index: run.file_index,
                    span,
                    tokens,
                    depth: run.depth + 1,
                });
            }
            let mut parts: Vec<(u64, usize, Vec<Window>)> = Vec::new();
            for (member, moved) in members.iter().zip(&steps) {
                let Some((to, stepped, more)) = *moved else {
                    continue;
                };
                let longer = Window { to, ..*member };
                match parts.iter_mut().find(|part| part.0 == stepped) {
                    Some(part) => part.2.push(longer),
                    None => parts.push((stepped, more, vec![longer])),
                }
            }
            for (stepped, more, part) in parts {
                if part.len() > 1 {
                    pending.push((part, mix(hash, stepped), tokens + more));
                }
            }
            break;
        }
    }
}

pub(super) fn candidates(runs: &[Run]) -> Vec<Candidate> {
    let mut seeds: HashMap<u64, (usize, Vec<Window>)> = HashMap::new();
    for (at, run) in runs.iter().enumerate() {
        for from in 0..run.items.len() {
            if !run.items[from].statement {
                continue;
            }
            if let Some((to, hash, tokens)) = seed(run, from) {
                let window = Window { run: at, from, to };
                seeds
                    .entry(hash)
                    .or_insert((tokens, Vec::new()))
                    .1
                    .push(window);
            }
        }
    }
    let mut out = Vec::new();
    for (hash, (tokens, members)) in seeds {
        let earlier = |member: &Window| before(&runs[member.run], member.from);
        let first = earlier(&members[0]);
        if first.is_some() && members.iter().all(|member| earlier(member) == first) {
            continue;
        }
        let members = apart(members);
        if members.len() > 1 {
            grow(runs, (members, hash, tokens), &mut out);
        }
    }
    out
}
