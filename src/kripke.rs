//! Possible-worlds (Kripke) models, product update and contraction.

use crate::value::Value;
use std::collections::HashMap;
use std::hash::BuildHasherDefault;
use std::hash::Hash;
use std::rc::Rc;

/// A fast hasher for the engine's internal maps (the Fx hash from rustc). The keys
/// are the engine's own, not untrusted input, so there's no need for SipHash.
#[derive(Default, Clone, Copy)]
pub struct Fx(u64);

impl std::hash::Hasher for Fx {
    #[inline]
    fn write(&mut self, bytes: &[u8]) {
        for chunk in bytes.chunks(8) {
            let mut b = [0u8; 8];
            b[..chunk.len()].copy_from_slice(chunk);
            self.add(u64::from_le_bytes(b));
        }
    }
    #[inline]
    fn write_u8(&mut self, i: u8) {
        self.add(i as u64)
    }
    #[inline]
    fn write_u16(&mut self, i: u16) {
        self.add(i as u64)
    }
    #[inline]
    fn write_u32(&mut self, i: u32) {
        self.add(i as u64)
    }
    #[inline]
    fn write_u64(&mut self, i: u64) {
        self.add(i)
    }
    #[inline]
    fn write_usize(&mut self, i: usize) {
        self.add(i as u64)
    }
    #[inline]
    fn finish(&self) -> u64 {
        self.0
    }
}

impl Fx {
    #[inline]
    fn add(&mut self, w: u64) {
        self.0 = (self.0.rotate_left(5) ^ w).wrapping_mul(0x51_7c_c1_b7_27_22_0a_95);
    }
}

pub type FxMap<K, V> = HashMap<K, V, BuildHasherDefault<Fx>>;

/// A cheap hash of a valuation: one word per value. It hashes less than the
/// derived `Hash` (a symbol by its length and first bytes, a tuple by its
/// length), which is fine: equal valuations still hash equal.
fn val_hash(vs: &[Value]) -> u64 {
    let mut h = Fx(vs.len() as u64);
    for v in vs {
        let w = match v {
            Value::Bool(b) => *b as u64 | 1 << 60,
            Value::Int(i) => *i as u64 ^ 2 << 60,
            Value::Sym(s) => {
                let b = s.as_bytes();
                let mut x = [0u8; 8];
                let k = b.len().min(8);
                x[..k].copy_from_slice(&b[..k]);
                u64::from_le_bytes(x) ^ (b.len() as u64) << 56 ^ 3 << 60
            }
            Value::Agent(w, a) => ((*w as u64) << 32 | *a as u64) ^ 4 << 60,
            Value::Tuple(t) => t.len() as u64 ^ 5 << 60,
            Value::Unknown => 6 << 60,
            Value::Formula(_) => 7 << 60,
            Value::Event(_) => 8 << 60,
        };
        h.add(w);
    }
    h.0
}

/// A valuation as a map key, hashed with `val_hash`.
#[derive(PartialEq, Eq)]
struct VKey<T>(T);
impl<T: std::ops::Deref<Target = [Value]>> Hash for VKey<T> {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        h.write_u64(val_hash(&self.0));
    }
}

#[derive(Clone, Debug)]
pub struct Model {
    pub vals: Vec<Rc<[Value]>>,
    /// rel[agent][world] = sorted successor worlds. Worlds an agent can't tell apart
    /// usually share one list.
    pub rel: Vec<Vec<Rc<[u32]>>>,
    pub actual: u32,
}

impl Model {
    pub fn n(&self) -> usize {
        self.vals.len()
    }
    pub fn succ(&self, a: u32, w: u32) -> &[u32] {
        &self.rel[a as usize][w as usize]
    }
    pub fn n_agents(&self) -> usize {
        self.rel.len()
    }
}

/// Supplies the event side of a product update.
pub trait Scenarios {
    type S: Clone + Eq + Hash;
    fn perceive(
        &mut self,
        m: &Model,
        agent: u32,
        s: &Self::S,
        w: u32,
    ) -> Result<Vec<Self::S>, String>;
    fn pre(&mut self, m: &Model, s: &Self::S, w: u32) -> Result<bool, String>;
    fn post(&mut self, m: &Model, s: &Self::S, w: u32) -> Result<Rc<[Value]>, String>;
}

/// Product update from the actual world paired with the real scenario.
/// Only nodes reachable from the actual node are built.
pub fn product<X: Scenarios>(
    m: &Model,
    real: X::S,
    sc: &mut X,
) -> Result<(Model, Vec<(u32, X::S)>), String> {
    let na = m.n_agents();
    // scenarios are interned: each distinct one is hashed once, and the inner loop
    // over successor worlds works on (world, scenario id) pairs
    let mut scen_id: FxMap<X::S, u32> = FxMap::default();
    let mut scens: Vec<X::S> = Vec::new();
    let mut intern = |s: X::S, scens: &mut Vec<X::S>| -> u32 {
        if let Some(&i) = scen_id.get(&s) {
            return i;
        }
        let i = scens.len() as u32;
        scen_id.insert(s.clone(), i);
        scens.push(s);
        i
    };
    let mut ids: FxMap<(u32, u32), u32> = FxMap::default();
    let mut nodes: Vec<(u32, u32)> = Vec::new();
    let mut pre_cache: FxMap<(u32, u32), bool> = FxMap::default();
    let mut succs: Vec<Vec<Rc<[u32]>>> = Vec::new();
    // an agent's successors depend only on the old successor list and the scenarios
    // they perceive, so nodes that agree on both share one list
    let mut memo: FxMap<(u32, usize, Vec<u32>), Rc<[u32]>> = FxMap::default();
    let r = intern(real, &mut scens);
    ids.insert((m.actual, r), 0);
    nodes.push((m.actual, r));
    let mut i = 0;
    while i < nodes.len() {
        let (w, si) = nodes[i];
        let s = scens[si as usize].clone();
        let mut per_agent = Vec::with_capacity(na);
        for a in 0..na as u32 {
            let ps: Vec<u32> = sc
                .perceive(m, a, &s, w)?
                .into_iter()
                .map(|x| intern(x, &mut scens))
                .collect();
            let mk = (a, m.rel[a as usize][w as usize].as_ptr() as usize, ps);
            if let Some(l) = memo.get(&mk) {
                per_agent.push(l.clone());
                continue;
            }
            let ps = &mk.2;
            let mut out = Vec::new();
            for &w2 in m.succ(a, w) {
                for &s2 in ps {
                    let key = (w2, s2);
                    if let Some(&id) = ids.get(&key) {
                        out.push(id);
                        continue;
                    }
                    let ok = match pre_cache.get(&key) {
                        Some(b) => *b,
                        None => {
                            let b = sc.pre(m, &scens[s2 as usize], w2)?;
                            pre_cache.insert(key, b);
                            b
                        }
                    };
                    if ok {
                        let id = nodes.len() as u32;
                        ids.insert(key, id);
                        nodes.push(key);
                        out.push(id);
                    }
                }
            }
            out.sort_unstable();
            out.dedup();
            let l: Rc<[u32]> = out.into();
            memo.insert(mk, l.clone());
            per_agent.push(l);
        }
        succs.push(per_agent);
        i += 1;
        if nodes.len() > 2_000_000 {
            return Err("the model grew past 2,000,000 possible worlds; simplify the story or reduce parameters".into());
        }
    }
    // new valuations are shared between the worlds that have the same one
    let old: std::collections::HashSet<usize> = m.vals.iter().map(|v| v.as_ptr() as usize).collect();
    let mut fresh: FxMap<VKey<Rc<[Value]>>, ()> = FxMap::default();
    let mut vals: Vec<Rc<[Value]>> = Vec::with_capacity(nodes.len());
    for (w, s) in &nodes {
        let v = VKey(sc.post(m, &scens[*s as usize], *w)?);
        if old.contains(&(v.0.as_ptr() as usize)) {
            vals.push(v.0);
        } else if let Some((k, _)) = fresh.get_key_value(&v) {
            vals.push(k.0.clone());
        } else {
            vals.push(v.0.clone());
            fresh.insert(v, ());
        }
    }
    let mut rel: Vec<Vec<Rc<[u32]>>> = vec![Vec::with_capacity(nodes.len()); na];
    for per in succs {
        for (a, out) in per.into_iter().enumerate() {
            rel[a].push(out);
        }
    }
    let nodes = nodes
        .into_iter()
        .map(|(w, s)| (w, scens[s as usize].clone()))
        .collect();
    Ok((
        Model {
            vals,
            rel,
            actual: 0,
        },
        nodes,
    ))
}

/// Keep only worlds reachable from the actual one, then merge bisimilar worlds.
pub fn contract(m: &Model) -> Model {
    let na = m.n_agents();
    // reachability
    let mut keep = vec![false; m.n()];
    let mut stack = vec![m.actual];
    keep[m.actual as usize] = true;
    while let Some(w) = stack.pop() {
        for a in 0..na {
            for &v in m.rel[a][w as usize].iter() {
                if !keep[v as usize] {
                    keep[v as usize] = true;
                    stack.push(v);
                }
            }
        }
    }
    // partition refinement
    let mut block: Vec<u32> = vec![u32::MAX; m.n()];
    {
        // worlds often share one valuation: look it up by address before by content
        let mut by_ptr: FxMap<usize, u32> = FxMap::default();
        let mut by_val: FxMap<VKey<&[Value]>, u32> = FxMap::default();
        for w in 0..m.n() {
            if !keep[w] {
                continue;
            }
            let p = m.vals[w].as_ptr() as usize;
            if let Some(&b) = by_ptr.get(&p) {
                block[w] = b;
                continue;
            }
            let n = by_val.len() as u32;
            let b = *by_val.entry(VKey(&m.vals[w][..])).or_insert(n);
            by_ptr.insert(p, b);
            block[w] = b;
        }
    }
    let mut count = block
        .iter()
        .filter(|b| **b != u32::MAX)
        .collect::<std::collections::HashSet<_>>()
        .len();
    // a world's signature: its block, then for each agent the id of its set of
    // successor blocks. Worlds sharing a successor list share the work.
    let mut scratch: Vec<u32> = Vec::new();
    let block_sets = |block: &[u32], scratch: &mut Vec<u32>| -> Vec<Vec<u32>> {
        // per agent, per world: id of the set of successor blocks
        let mut ids_by_set: FxMap<Vec<u32>, u32> = FxMap::default();
        let mut out = Vec::with_capacity(na);
        for a in 0..na {
            let mut by_list: FxMap<usize, u32> = FxMap::default();
            let mut ids = vec![u32::MAX; m.n()];
            for w in 0..m.n() {
                if !keep[w] {
                    continue;
                }
                let l = &m.rel[a][w];
                let p = l.as_ptr() as usize ^ (l.len() << 48);
                if let Some(&id) = by_list.get(&p) {
                    ids[w] = id;
                    continue;
                }
                scratch.clear();
                scratch.extend(l.iter().map(|v| block[*v as usize]));
                scratch.sort_unstable();
                scratch.dedup();
                let n = ids_by_set.len() as u32;
                let id = match ids_by_set.get(scratch.as_slice()) {
                    Some(&id) => id,
                    None => {
                        ids_by_set.insert(scratch.clone(), n);
                        n
                    }
                };
                by_list.insert(p, id);
                ids[w] = id;
            }
            out.push(ids);
        }
        out
    };
    loop {
        let sets = block_sets(&block, &mut scratch);
        let mut sigs: FxMap<Vec<u32>, u32> = FxMap::default();
        let mut nb = vec![u32::MAX; m.n()];
        for w in 0..m.n() {
            if !keep[w] {
                continue;
            }
            let mut sig = Vec::with_capacity(1 + na);
            sig.push(block[w]);
            for ids in &sets {
                sig.push(ids[w]);
            }
            let n = sigs.len() as u32;
            nb[w] = *sigs.entry(sig).or_insert(n);
        }
        let nc = sigs.len();
        block = nb;
        if nc == count {
            break;
        }
        count = nc;
    }
    let mut rep: Vec<Option<usize>> = vec![None; count];
    for w in 0..m.n() {
        if keep[w] && rep[block[w] as usize].is_none() {
            rep[block[w] as usize] = Some(w);
        }
    }
    let vals: Vec<Rc<[Value]>> = rep.iter().map(|r| m.vals[r.unwrap()].clone()).collect();
    let mut rel: Vec<Vec<Rc<[u32]>>> = vec![Vec::with_capacity(count); na];
    for a in 0..na {
        let mut shared: FxMap<usize, Rc<[u32]>> = FxMap::default();
        for r in &rep {
            let w = r.unwrap();
            let l = &m.rel[a][w];
            let p = l.as_ptr() as usize ^ (l.len() << 48);
            if let Some(x) = shared.get(&p) {
                rel[a].push(x.clone());
                continue;
            }
            let mut bs: Vec<u32> = l.iter().map(|v| block[*v as usize]).collect();
            bs.sort_unstable();
            bs.dedup();
            let x: Rc<[u32]> = bs.into();
            shared.insert(p, x.clone());
            rel[a].push(x);
        }
    }
    Model {
        vals,
        rel,
        actual: block[m.actual as usize],
    }
}
