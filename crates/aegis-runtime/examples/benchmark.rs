use aegis_runtime::*;
use std::{hint::black_box,time::Instant};
fn main(){
 let p=Policy{words:[MAGIC,7,11,12,13,14,15,70,70,100,10,50,20]};
 let mut samples=Vec::with_capacity(100_000);
 let mut accepted=0u64;
 for _ in 0..100_000{
  let mut g=State::start(p).unwrap();let mut a=State::start(p).unwrap();
  assert_eq!(g.observe(13,7,1,1,100).code,OK);
  let start=Instant::now();
  let r=black_box(&mut g).reserve(11,7,1,10,100);
  let grant=black_box(&mut g).dispatch(r.token,100);
  let ack=black_box(&mut a).apply(14,grant,101);
  let settled=black_box(&mut g).settle(grant.token,Some(ack));
  let ns=start.elapsed().as_nanos();samples.push(ns);
  assert_eq!(settled.code,OK);assert!(g.invariant()&&a.invariant());accepted+=1;
 }
 samples.sort_unstable();
 let quant=|p:usize|samples[(samples.len()-1)*p/1000];
 println!("{{\"schema\":\"aegis.host-benchmark/v1\",\"mode\":\"host_rust_only\",\"samples\":{},\"accepted\":{},\"state_bytes\":{},\"p50_ns\":{},\"p95_ns\":{},\"p99_ns\":{},\"p999_ns\":{},\"max_ns\":{},\"scope\":\"four Rust transitions plus clock measurement; no IPC, signing, QNX or WCET\"}}",samples.len(),accepted,core::mem::size_of::<State>(),quant(500),quant(950),quant(990),quant(999),samples[samples.len()-1]);
}
