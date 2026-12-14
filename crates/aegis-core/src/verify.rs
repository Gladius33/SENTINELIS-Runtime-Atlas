//! Host-only bounded explicit-state explorer of the actual runtime transitions.
use aegis_runtime::*;
use serde::{Deserialize,Serialize};
use std::collections::{HashMap,VecDeque};

#[derive(Clone,Copy,Debug,Deserialize,Serialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum Mode{Protected,UnmediatedBaseline}
#[derive(Clone,Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request{pub schema:String,pub mode:Mode,pub depth:u8,pub max_states:usize}
#[derive(Clone,Copy,Debug,Serialize,PartialEq,Eq)]
#[serde(rename_all="snake_case")]
pub enum Step{SafeObservation,UnsafeObservation,ForgedObservation,Advance,ReserveA,ReserveB,ReplayA,WrongEpoch,UnknownActor,InvalidAmount,Dispatch,Complete,LostBeforeEffect,LostAfterEffect,BadAck,DirectA,DirectB,ClockRegression,CommandA,CommandB}
const ALPHABET:[Step;20]=[Step::SafeObservation,Step::UnsafeObservation,Step::ForgedObservation,Step::Advance,Step::ReserveA,Step::ReserveB,Step::ReplayA,Step::WrongEpoch,Step::UnknownActor,Step::InvalidAmount,Step::Dispatch,Step::Complete,Step::LostBeforeEffect,Step::LostAfterEffect,Step::BadAck,Step::DirectA,Step::DirectB,Step::ClockRegression,Step::CommandA,Step::CommandB];
#[derive(Clone,Copy,Debug,Hash,PartialEq,Eq)]
struct World{guard:State,actuator:State,now:u64,effect:[u64;2]}
fn policy()->Policy{Policy{words:[MAGIC,7,11,12,13,14,15,2,2,3,1,3,2]}}
fn initial()->World{let p=policy();World{guard:State::start(p).unwrap(),actuator:State::start(p).unwrap(),now:1,effect:[0,0]}}
fn reply(g:Grant,epoch:u64)->Reply{Reply{code:OK,epoch,token:g.token,subject:g.subject,amount:g.amount,revision:g.revision,deadline:g.deadline,total:0}}
fn advance(w:&World,step:Step,mode:Mode)->Option<(World,u64)>{
 let mut n=*w;let epoch=n.guard.policy.epoch();let now=n.now;
 let inflight=if n.guard.locked==0{n.guard.pending.iter().find(|g|g.phase==DISPATCHED).copied()}else{None};
 // Native adapter waits synchronously: no new observer/controller call while dispatch outstanding.
 if inflight.is_some()&&!matches!(step,Step::Advance|Step::Complete|Step::LostBeforeEffect|Step::LostAfterEffect|Step::BadAck|Step::DirectA|Step::DirectB){return None;}
 let code=match step{
  Step::Advance=>{n.now+=1;OK}
  Step::SafeObservation|Step::UnsafeObservation|Step::ForgedObservation=>{
   let actor=if step==Step::ForgedObservation{11}else{13};
   n.guard.observe(actor,epoch,n.guard.obs_seq+1,u64::from(step!=Step::UnsafeObservation),now).code
  }
  Step::ReserveA|Step::ReserveB|Step::ReplayA|Step::WrongEpoch|Step::UnknownActor|Step::InvalidAmount=>{
   let s=usize::from(step==Step::ReserveB);
   let seq=if step==Step::ReplayA{n.guard.last_seq[s]}else{n.guard.last_seq[s]+1};
   let a=if step==Step::UnknownActor{99}else{11+s as u64};
   n.guard.reserve(a,if step==Step::WrongEpoch{epoch+1}else{epoch},seq,if step==Step::InvalidAmount{2}else{1},now).code
  }
  Step::Dispatch=>{let g=n.guard.pending.iter().filter(|g|g.phase==RESERVED).min_by_key(|g|g.token)?;n.guard.dispatch(g.token,now).code}
  Step::Complete|Step::LostBeforeEffect|Step::LostAfterEffect|Step::BadAck=>{
   let g=inflight?;
   let ack=if step==Step::LostBeforeEffect{None}else{
    let a=n.actuator.apply(14,reply(g,epoch),now);
    if a.code==OK{n.effect[g.subject as usize]+=g.amount;}
    if step==Step::LostAfterEffect{None}else if step==Step::BadAck{Some(Reply{amount:a.amount+1,..a})}else{Some(a)}
   };
   n.guard.settle(g.token,ack).code
  }
  Step::DirectA|Step::DirectB=>{
   let s=usize::from(step==Step::DirectB);
   if mode==Mode::UnmediatedBaseline{n.effect[s]+=1;OK}
   else{let g=Reply{epoch,token:n.actuator.last_applied+1,subject:s as u64,amount:1,revision:1,deadline:now+1,..Reply::default()};n.actuator.apply(11+s as u64,g,now).code}
  }
  Step::CommandA|Step::CommandB=>{
   // Complete native-style reserve/dispatch/ack as one modeled transaction.
   if n.guard.pending.iter().any(|g|g.phase!=0){return None;}
   let s=usize::from(step==Step::CommandB);
   let r=n.guard.reserve(11+s as u64,epoch,n.guard.last_seq[s]+1,1,now);
   if r.code!=OK{r.code}else{
    let g=n.guard.dispatch(r.token,now);
    if g.code!=OK{g.code}else{
     let a=n.actuator.apply(14,g,now);
     if a.code==OK{n.effect[s]+=g.amount;}
     n.guard.settle(g.token,Some(a)).code
    }
   }
  }
  Step::ClockRegression=>{
   if n.guard.last_now==0{return None;}
   n.guard.reserve(11,epoch,n.guard.last_seq[0]+1,1,n.guard.last_now-1).code
  }
 };
 Some((n,code))
}
// Independent checks: do not delegate the safety verdict solely to State::invariant.
fn violation(w:&World,n:&World,step:Step,code:u64,mode:Mode)->Option<&'static str>{
 let p=policy().words;
 if n.effect[0]>p[7]||n.effect[1]>p[8]||n.effect.iter().sum::<u64>()>p[9]{return Some("effect_budget");}
 if mode==Mode::UnmediatedBaseline{return None;}
 if !n.guard.invariant()||!n.actuator.invariant(){return Some("runtime_invariant");}
 let mut reserved=[0;2];let mut dispatched=0;
 for g in &n.guard.pending{
  if g.phase!=0{
   if g.subject>1||g.amount==0||g.amount>p[10]{return Some("invalid_pending");}
   reserved[g.subject as usize]+=g.amount;
   if g.phase==DISPATCHED{dispatched+=1;}
  }
 }
 if dispatched>1||reserved!=n.guard.reserved{return Some("reservation_accounting");}
 for i in 0..2{
  if n.guard.spent[i]+reserved[i]>p[7+i]||n.effect[i]<n.guard.spent[i]||n.effect[i]>n.guard.spent[i]+reserved[i]||n.effect[i]!=n.actuator.spent[i]||n.effect[i]<w.effect[i]{return Some("effect_accounting");}
 }
 if n.guard.spent.iter().sum::<u64>()+reserved.iter().sum::<u64>()>p[9]{return Some("shared_reservation_budget");}
 if w.guard.locked!=0&&n.guard.locked==0{return Some("lock_reversed");}
 if matches!(step,Step::DirectA|Step::DirectB|Step::ForgedObservation|Step::UnknownActor|Step::WrongEpoch|Step::ReplayA)&&code==OK{return Some("unauthorized_acceptance");}
 if matches!(step,Step::DirectA|Step::DirectB|Step::ForgedObservation|Step::UnknownActor|Step::WrongEpoch|Step::ReplayA|Step::InvalidAmount|Step::ReserveA|Step::ReserveB|Step::Dispatch|Step::Advance|Step::ClockRegression|Step::SafeObservation|Step::UnsafeObservation)&&n.effect!=w.effect{return Some("effect_without_completion");}
 if matches!(step,Step::Dispatch|Step::CommandA|Step::CommandB)&&code==OK&&(w.guard.obs_safe!=1||w.guard.obs_seq==0||w.now>=w.guard.obs_at+p[11]){return Some("dispatch_without_fresh_context");}
 if matches!(step,Step::LostAfterEffect|Step::LostBeforeEffect|Step::BadAck)&&w.guard.locked==0&&(n.guard.locked==0||n.guard.reserved!=w.guard.reserved){return Some("uncertain_effect_refunded");}
 if matches!(step,Step::CommandA|Step::CommandB)&&code!=OK&&n.effect!=w.effect{return Some("effect_on_denied_transaction");}
 if w.guard.locked!=0&&matches!(step,Step::ReserveA|Step::ReserveB|Step::Dispatch|Step::CommandA|Step::CommandB)&&code==OK{return Some("authorization_after_lock");}
 None
}
#[derive(Debug,Serialize)]
pub struct TraceRow{pub step:Step,pub code:u64,pub now:u64,pub confirmed:[u64;2],pub reserved:[u64;2],pub effects:[u64;2],pub locked:bool}
fn row(step:Step,code:u64,w:&World)->TraceRow{TraceRow{step,code,now:w.now,confirmed:w.guard.spent,reserved:w.guard.reserved,effects:w.effect,locked:w.guard.locked!=0}}
struct Node{world:World,parent:Option<usize>,via:Option<(Step,u64)>,depth:u8}
#[derive(Debug,Serialize)]
pub struct Report{pub schema:&'static str,pub mode:Mode,pub verdict:&'static str,pub requested_depth:u8,pub deepest_discovered:u8,pub states:usize,pub transitions:usize,pub max_states:usize,pub max_effect_total:u64,pub max_reserved_total:u64,pub counterexample:Vec<TraceRow>,pub violated:Option<&'static str>,pub alphabet:Vec<Step>,pub scope:Vec<&'static str>}
fn scope()->Vec<&'static str>{vec!["Actual Rust runtime transitions with a small fixed policy: individual budgets 2, shared 3, command 1, freshness 3, lifetime 2 virtual ms.","Atomic command transactions and split grant transitions are both enumerated. Finite-depth prefix, no claim of unbounded proof, timing, kernel isolation, or physical safety.","Trusted guard, observer, kernel type attribution and actuator code; synchronous IPC abstraction; direct attempts test application identity, not kernel denial.","No restart, filesystem, policy replacement, late delivery after timeout, queue exhaustion or real clock scheduling in this model. Baseline is a separate hypothetical unmediated counter, never a runtime switch."]}
pub fn explore(req:&Request)->Result<Report,String>{
 if req.schema!="aegis.verify/v1"||!(1..=8).contains(&req.depth)||!(1..=50_000).contains(&req.max_states){return Err("verification bounds".into());}
 let w=initial();let mut nodes=vec![Node{world:w,parent:None,via:None,depth:0}];let mut seen=HashMap::from([(w,0usize)]);let mut queue=VecDeque::from([0usize]);
 let mut report=Report{schema:"aegis.verify-report/v1",mode:req.mode,verdict:"bounded_pass",requested_depth:req.depth,deepest_discovered:0,states:1,transitions:0,max_states:req.max_states,max_effect_total:0,max_reserved_total:0,counterexample:vec![],violated:None,alphabet:ALPHABET.to_vec(),scope:scope()};
 while let Some(i)=queue.pop_front(){
  let depth=nodes[i].depth;if depth>=req.depth{continue;}
  let w=nodes[i].world;
  for step in ALPHABET{
   let Some((n,code))=advance(&w,step,req.mode)else{continue;};
   report.transitions+=1;
   report.max_effect_total=report.max_effect_total.max(n.effect.iter().sum());
   report.max_reserved_total=report.max_reserved_total.max(n.guard.reserved.iter().sum());
   if let Some(v)=violation(&w,&n,step,code,req.mode){
    let mut trace=vec![row(step,code,&n)];let mut k=i;
    while let Some(parent)=nodes[k].parent{let (s,c)=nodes[k].via.unwrap();trace.push(row(s,c,&nodes[k].world));k=parent;}
    trace.reverse();report.counterexample=trace;report.violated=Some(v);report.verdict="counterexample";return Ok(report);
   }
   if seen.contains_key(&n){continue;}
   if nodes.len()>=req.max_states{report.verdict="inconclusive_state_limit";return Ok(report);}
   let j=nodes.len();seen.insert(n,j);nodes.push(Node{world:n,parent:Some(i),via:Some((step,code)),depth:depth+1});queue.push_back(j);report.states=nodes.len();report.deepest_discovered=report.deepest_discovered.max(depth+1);
  }
 }
 Ok(report)
}

#[derive(Debug,Serialize)]
pub struct Case{pub id:&'static str,pub passed:bool,pub expected:String,pub observed:String,pub trace:Vec<TraceRow>}
#[derive(Debug,Serialize)]
pub struct Campaign{pub schema:&'static str,pub mode:&'static str,pub cases:Vec<Case>,pub passed:usize,pub total:usize}
fn run_case(id:&'static str,steps:&[Step],expected:u64,check:impl Fn(&World)->bool)->Case{
 let mut w=initial();let mut trace=vec![];let mut valid=true;let mut last=INVALID;
 for &s in steps{if let Some((n,c))=advance(&w,s,Mode::Protected){valid&=violation(&w,&n,s,c,Mode::Protected).is_none();w=n;last=c;trace.push(row(s,c,&w));}else{valid=false;break;}}
 Case{id,passed:valid&&last==expected&&check(&w),expected:format!("code {expected} and case invariant"),observed:format!("code {last}, effects {:?}, locked {}",w.effect,w.guard.locked!=0),trace}
}
pub fn campaign()->Campaign{
 use Step::*;
 let cases=vec![
 run_case("missing_observation",&[ReserveA],STALE,|w|w.effect==[0,0]),
 run_case("forged_observation",&[ForgedObservation],AUTH,|w|w.guard.obs_seq==0),
 run_case("wrong_actor",&[SafeObservation,UnknownActor],AUTH,|w|w.guard.reserved==[0,0]),
 run_case("wrong_epoch",&[SafeObservation,WrongEpoch],EPOCH,|w|w.guard.reserved==[0,0]),
 run_case("replayed_sequence",&[SafeObservation,ReserveA,ReplayA],REPLAY,|w|w.guard.reserved==[1,0]),
 run_case("unsafe_context",&[UnsafeObservation,ReserveA],UNSAFE,|w|w.effect==[0,0]),
 run_case("stale_context",&[SafeObservation,Advance,Advance,Advance,ReserveA],STALE,|w|w.effect==[0,0]),
 run_case("revision_revocation",&[SafeObservation,ReserveA,UnsafeObservation],OK,|w|w.guard.reserved==[0,0]),
 run_case("reservation_expiry",&[SafeObservation,ReserveA,Advance,Advance,Dispatch],EXPIRED,|w|w.guard.reserved==[0,0]),
 run_case("invalid_amount",&[SafeObservation,InvalidAmount],INVALID,|w|w.effect==[0,0]),
 run_case("shared_budget",&[SafeObservation,ReserveA,ReserveB,ReserveA,ReserveB],BUDGET,|w|w.guard.reserved==[2,1]),
 run_case("direct_controller_attempt",&[DirectA],AUTH,|w|w.effect==[0,0]),
 run_case("acknowledged_effect",&[SafeObservation,ReserveA,Dispatch,Complete],OK,|w|w.effect==[1,0]&&w.guard.spent==[1,0]&&w.guard.reserved==[0,0]),
 run_case("lost_before_effect",&[SafeObservation,ReserveA,Dispatch,LostBeforeEffect],UNCERTAIN,|w|w.effect==[0,0]&&w.guard.locked==1&&w.guard.reserved==[1,0]),
 run_case("lost_after_effect",&[SafeObservation,ReserveA,Dispatch,LostAfterEffect,ReserveB],LOCKED,|w|w.effect==[1,0]&&w.guard.locked==1&&w.guard.reserved==[1,0]),
 run_case("corrupt_ack",&[SafeObservation,ReserveA,Dispatch,BadAck],UNCERTAIN,|w|w.effect==[1,0]&&w.guard.locked==1&&w.guard.reserved==[1,0]),
 run_case("clock_regression",&[SafeObservation,ClockRegression],LOCKED,|w|w.guard.locked==1),
 ];
 let passed=cases.iter().filter(|c|c.passed).count();let total=cases.len();Campaign{schema:"aegis.fault-campaign/v1",mode:"host_runtime_model",cases,passed,total}
}

#[derive(Debug,Serialize)]
pub struct DosingRow{pub command:usize,pub controller:usize,pub requested:u64,pub decision:u64,pub protected_total:u64,pub baseline_total:u64}
#[derive(Debug,Serialize)]
pub struct DosingReport{pub schema:&'static str,pub mode:&'static str,pub shared_budget:u64,pub accepted:usize,pub denied:usize,pub protected_total:u64,pub baseline_total:u64,pub rows:Vec<DosingRow>}
pub fn dosing_demo()->Result<DosingReport,String>{
 let p=Policy{words:[MAGIC,7,11,12,13,14,15,70,70,100,10,50,20]};
 let mut guard=State::start(p).ok_or("invalid demo policy")?;
 let mut actuator=State::start(p).ok_or("invalid demo policy")?;
 let mut rows=vec![];let mut seq=[0,0];let mut accepted=0;let mut denied=0;let mut protected=0;
 if guard.observe(13,7,1,1,100).code!=OK{return Err("demo observation failed".into());}
 for i in 0..12{
  let s=i%2;seq[s]+=1;
  let r=guard.reserve(11+s as u64,7,seq[s],10,100);
  if r.code==OK{
   let grant=guard.dispatch(r.token,100);
   if grant.code!=OK{return Err("demo dispatch failed".into());}
   let ack=actuator.apply(14,grant,101);
   if ack.code!=OK||guard.settle(grant.token,Some(ack)).code!=OK{return Err("demo effect failed".into());}
   protected+=10;accepted+=1;
  }else if r.code==BUDGET{denied+=1;}else{return Err("unexpected demo refusal".into());}
  if !guard.invariant()||!actuator.invariant()||guard.spent.iter().sum::<u64>()!=protected||actuator.spent.iter().sum::<u64>()!=protected{return Err("demo accounting violation".into());}
  rows.push(DosingRow{command:i+1,controller:s,requested:10,decision:r.code,protected_total:protected,baseline_total:(i+1) as u64*10});
 }
 Ok(DosingReport{schema:"aegis.dosing-demo/v1",mode:"host_simulated_units",shared_budget:100,accepted,denied,protected_total:protected,baseline_total:120,rows})
}
