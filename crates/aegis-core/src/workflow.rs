//! Deterministic host workflow engine. Virtual concurrency, no I/O or actuation.
use crate::{audit::{AuditEntry,AuditLedger,AuditPayload,Event,Evidence},subject::{Status,Semantic,Index,Record}};
use serde::{Deserialize,Serialize};
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};

const MAX_SUBJECTS:usize=256;
const MAX_TASKS:usize=32;
const MAX_SLOTS:usize=2048;
const MAX_MS:u64=60_000;
fn id(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.:-".contains(&b))}
fn sha<T:Serialize>(v:&T)->Result<String,String>{Ok(format!("{:x}",Sha256::digest(serde_json::to_vec(v).map_err(|e|e.to_string())?)))}

#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SubjectSpec{pub id:String,pub kind:String,#[serde(default)]pub attributes:BTreeMap<String,String>}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(tag="type",rename_all="snake_case",deny_unknown_fields)]
pub enum Selector{All,Ids{ids:Vec<String>},Kind{kind:String}}
impl Selector{fn matches(&self,s:&SubjectSpec)->bool{match self{Self::All=>true,Self::Ids{ids}=>ids.contains(&s.id),Self::Kind{kind}=>kind==&s.kind}}}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dependency{pub task:String,pub status:Status,#[serde(default)]pub semantic:Option<Semantic>}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Condition{pub attribute:String,pub equals:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Outcome{pub status:Status,pub semantic:Semantic,pub duration_ms:u64}
impl Outcome{
 fn valid(&self)->bool{self.duration_ms<=MAX_MS&&matches!(self.status,Status::Success|Status::Failed|Status::Timeout|Status::Unknown)&&
 (self.status==Status::Success||self.semantic==Semantic::Unknown)}
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(tag="type",rename_all="snake_case",deny_unknown_fields)]
pub enum Action{
 Check{attribute:String,equals:String,duration_ms:u64},
 Noop{duration_ms:u64},
 Simulate{default:Outcome,#[serde(default)]overrides:BTreeMap<String,Vec<Outcome>>}
}
impl Action{
 fn outcome(&self,s:&SubjectSpec,attempt:u32)->Outcome{
  match self{
   Self::Check{attribute,equals,duration_ms}=>match s.attributes.get(attribute){
    Some(value)=>Outcome{status:Status::Success,semantic:if value==equals{Semantic::Positive}else{Semantic::NoMatch},duration_ms:*duration_ms},
    None=>Outcome{status:Status::Unknown,semantic:Semantic::Unknown,duration_ms:*duration_ms}},
   Self::Noop{duration_ms}=>Outcome{status:Status::Success,semantic:Semantic::Neutral,duration_ms:*duration_ms},
   Self::Simulate{default,overrides}=>overrides.get(&s.id).and_then(|v|v.get(attempt as usize-1)).unwrap_or(default).clone()
  }
 }
}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task{pub id:String,pub selector:Selector,#[serde(default)]pub after:Vec<Dependency>,#[serde(default)]pub condition:Option<Condition>,pub action:Action,pub timeout_ms:u64,#[serde(default)]pub retries:u8}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Workflow{pub schema:String,pub run_id:String,#[serde(default)]pub source_snapshot_sha256:Option<String>,pub parallelism:usize,pub subjects:Vec<SubjectSpec>,pub tasks:Vec<Task>}
fn attribute(k:&str,v:&str)->bool{id(k)&&v.len()<=512}
impl Workflow{
 pub fn validate(&self)->Result<Vec<usize>,String>{
  if self.schema!="aegis.workflow/v1"||!id(&self.run_id)||!(1..=16).contains(&self.parallelism)||self.subjects.is_empty()||self.subjects.len()>MAX_SUBJECTS||self.tasks.is_empty()||self.tasks.len()>MAX_TASKS||self.subjects.len()*self.tasks.len()>MAX_SLOTS{return Err("workflow bounds".into());}
  if let Some(h)=&self.source_snapshot_sha256{Evidence::new("source_snapshot","workflow",h).map_err(|_|"invalid source digest")?;}
  let mut subjects=BTreeSet::new();
  for s in &self.subjects{if !id(&s.id)||!id(&s.kind)||!subjects.insert(s.id.as_str())||s.attributes.len()>32||s.attributes.iter().any(|(k,v)|!attribute(k,v)){return Err("invalid or duplicate subject".into());}}
  let mut tasks=BTreeMap::new();
  for (i,t) in self.tasks.iter().enumerate(){if !id(&t.id)||tasks.insert(t.id.as_str(),i).is_some()||t.timeout_ms==0||t.timeout_ms>MAX_MS||t.retries>2||t.after.len()>MAX_TASKS{return Err("invalid or duplicate task".into());}}
  for t in &self.tasks{
   match &t.selector{
    Selector::All=>{},
    Selector::Kind{kind} if id(kind)=>{},
    Selector::Ids{ids} if !ids.is_empty()&&ids.len()<=MAX_SUBJECTS&&ids.iter().all(|x|subjects.contains(x.as_str()))&&ids.iter().collect::<BTreeSet<_>>().len()==ids.len()=>{},
    _=>return Err("invalid selector".into())
   }
   if let Some(c)=&t.condition{if !attribute(&c.attribute,&c.equals){return Err("invalid condition".into());}}
   let mut seen=BTreeSet::new();
   for d in &t.after{
    if d.task==t.id||!tasks.contains_key(d.task.as_str())||!seen.insert(&d.task)||!matches!(d.status,Status::Success|Status::Failed|Status::Timeout|Status::Unknown)||(d.status!=Status::Success&&d.semantic.is_some_and(|s|s!=Semantic::Unknown)){return Err("invalid dependency".into());}
   }
   match &t.action{
    Action::Check{attribute:k,equals,duration_ms} if attribute(k,equals)&&*duration_ms<=MAX_MS=>{},
    Action::Noop{duration_ms} if *duration_ms<=MAX_MS=>{},
    Action::Simulate{default,overrides} if default.valid()&&overrides.len()<=MAX_SUBJECTS&&overrides.iter().all(|(s,v)|subjects.contains(s.as_str())&& !v.is_empty()&&v.len()<=usize::from(t.retries)+1&&v.iter().all(Outcome::valid))=>{},
    _=>return Err("invalid action".into())
   }
  }
  // Deterministic topological order (task input order is not authority).
  let mut done=BTreeSet::new();let mut order=Vec::new();
  while order.len()<self.tasks.len(){
   let next=tasks.iter().find(|(name,i)|!done.contains(**name)&&self.tasks[**i].after.iter().all(|d|done.contains(d.task.as_str())));
   let Some((name,i))=next else{return Err("dependency cycle".into());};
   done.insert(*name);order.push(*i);
  }
  Ok(order)
 }
}
#[derive(Clone,Debug,Serialize)]
pub struct Attempt{pub task:String,pub subject:String,pub attempt:u32,pub start_ms:u64,pub end_ms:u64,pub status:Status,pub semantic:Semantic,pub reason:String,pub evidence_sha256:String}
#[derive(Clone,Debug,Serialize)]
pub struct Final{pub task:String,pub subject:String,pub disposition:String,pub record:Option<Attempt>}
#[derive(Clone,Debug,Serialize)]
pub struct Trace{pub sequence:u64,pub time_ms:u64,pub event:String,pub task:String,pub subject:String,pub attempt:u32}
#[derive(Debug,Serialize)]
pub struct Report{pub schema:String,pub run_id:String,pub mode:String,pub workflow_sha256:String,pub source_snapshot_sha256:Option<String>,pub virtual_elapsed_ms:u64,pub peak_parallelism:usize,pub attempts:Vec<Attempt>,pub finals:Vec<Final>,pub events:Vec<Trace>,pub report_sha256:String}
#[derive(Clone)]
enum Slot{Pending,Running{start:u64,end:u64,outcome:Outcome,reason:String},Done(Final)}
fn trace(ledger:&mut AuditLedger,events:&mut Vec<Trace>,run:&str,now:u64,event:&str,t:&Task,s:&SubjectSpec,attempt:u32)->Result<(),String>{
 let seq=events.len() as u64+1;
 let detail=format!("virtual_ms={now};task={};subject={};attempt={attempt}",t.id,s.id);
 // The wall-clock field is a zero sentinel in simulation; logical time is in the event detail and trace.
 let payload=AuditPayload::Event(Event::new(event,&detail).map_err(|_|"audit event")?);
 ledger.append(AuditEntry::new(run,seq,0,payload).map_err(|_|"audit entry")?).map_err(|_|"audit order")?;
 events.push(Trace{sequence:seq,time_ms:now,event:event.into(),task:t.id.clone(),subject:s.id.clone(),attempt});Ok(())
}
fn final_row(t:&Task,s:&SubjectSpec,disposition:&str,record:Option<Attempt>)->Final{Final{task:t.id.clone(),subject:s.id.clone(),disposition:disposition.into(),record}}
pub fn execute(w:&Workflow)->Result<Report,String>{
 let order=w.validate()?;let n=w.subjects.len();let count=n*w.tasks.len();
 let by_id:BTreeMap<_,_>=w.tasks.iter().enumerate().map(|(i,t)|(t.id.as_str(),i)).collect();
 let mut slots=vec![Slot::Pending;count];let mut numbers=vec![0u32;count];let mut attempts=Vec::new();let mut events=Vec::new();
 let mut ledger=AuditLedger::new(&w.run_id).map_err(|_|"audit run")?;
 let mut now=0u64;let mut peak=0usize;let workflow_digest=sha(w)?;let mut index=Index::default();
 loop{
  // Commit all completions at the current instant before evaluating dependent tasks.
  for i in 0..count{
   let Slot::Running{start,end,outcome,reason}=&slots[i]else{continue};
   if *end!=now{continue;}
   let (start,end,outcome,reason)=(*start,*end,outcome.clone(),reason.clone());
   let t=&w.tasks[i/n];let s=&w.subjects[i%n];
   let mut a=Attempt{task:t.id.clone(),subject:s.id.clone(),attempt:numbers[i],start_ms:start,end_ms:end,status:outcome.status,semantic:outcome.semantic,reason,evidence_sha256:String::new()};
   a.evidence_sha256=sha(&(&w.run_id,&workflow_digest,&a))?;
   index.publish(Record{task:a.task.clone(),subject:a.subject.clone(),attempt:a.attempt,status:a.status,semantic:a.semantic})?;
   Evidence::new("simulated_attempt",&format!("attempt:{}",attempts.len()+1),&a.evidence_sha256).map_err(|_|"audit evidence")?;
   trace(&mut ledger,&mut events,&w.run_id,now,"attempt_finished",t,s,numbers[i])?;
   attempts.push(a.clone());
   if matches!(a.status,Status::Failed|Status::Timeout)&&numbers[i]<=u32::from(t.retries){
    slots[i]=Slot::Pending;
    trace(&mut ledger,&mut events,&w.run_id,now,"retry_ready",t,s,numbers[i])?;
   }else{
    slots[i]=Slot::Done(final_row(t,s,"executed",Some(a)));
    trace(&mut ledger,&mut events,&w.run_id,now,"subject_final",t,s,numbers[i])?;
   }
  }
  let mut ready=Vec::new();
  // Dependencies are same-subject AND joins, never task-wide barriers.
  for &ti in &order{let t=&w.tasks[ti];for (si,s) in w.subjects.iter().enumerate(){
   let i=ti*n+si;if !matches!(slots[i],Slot::Pending){continue;}
   let mut disposition=None;let mut waiting=false;
   if !t.selector.matches(s){disposition=Some("not_selected");}
   else{
    for d in &t.after{
     match &slots[by_id[d.task.as_str()]*n+si]{
      Slot::Done(f)=>{if !f.record.as_ref().is_some_and(|r|r.status==d.status&&d.semantic.map_or(true,|v|v==r.semantic)){disposition=Some("dependency_unmatched");break;}},
      _=>waiting=true
     }
    }
    if disposition.is_none()&&!waiting{
     if let Some(c)=&t.condition{
      disposition=match s.attributes.get(&c.attribute){None=>Some("condition_unknown"),Some(v) if v!=&c.equals=>Some("condition_false"),_=>None};
     }
    }
   }
   if let Some(d)=disposition{
    slots[i]=Slot::Done(final_row(t,s,d,None));trace(&mut ledger,&mut events,&w.run_id,now,d,t,s,0)?;
   }else if !waiting{ready.push(i);}
  }}
  let mut running=slots.iter().filter(|s|matches!(s,Slot::Running{..})).count();
  // Prefer newly eligible downstream tasks, then deterministic subject order.
  ready.sort_by_key(|i|(std::cmp::Reverse(w.tasks[*i/n].after.len()),*i));
  for i in ready.into_iter().take(w.parallelism-running){
   let t=&w.tasks[i/n];let s=&w.subjects[i%n];numbers[i]+=1;
   let mut o=t.action.outcome(s,numbers[i]);let duration=o.duration_ms.min(t.timeout_ms);
   let reason=if o.duration_ms>t.timeout_ms{o.status=Status::Timeout;o.semantic=Semantic::Unknown;"virtual_deadline"}else{"simulated_outcome"};
   slots[i]=Slot::Running{start:now,end:now+duration,outcome:o,reason:reason.into()};
   trace(&mut ledger,&mut events,&w.run_id,now,"attempt_started",t,s,numbers[i])?;running+=1;peak=peak.max(running);
  }
  if slots.iter().all(|s|matches!(s,Slot::Done(_))){break;}
  now=slots.iter().filter_map(|s|if let Slot::Running{end,..}=s{Some(*end)}else{None}).min().ok_or("scheduler stalled")?;
 }
 let finals=slots.into_iter().map(|s|if let Slot::Done(f)=s{Ok(f)}else{Err("unfinished slot")}).collect::<Result<Vec<_>,_>>()?;
 let mut report=Report{schema:"aegis.workflow-report/v1".into(),run_id:w.run_id.clone(),mode:"virtual_simulation".into(),workflow_sha256:workflow_digest,source_snapshot_sha256:w.source_snapshot_sha256.clone(),virtual_elapsed_ms:now,peak_parallelism:peak,attempts,finals,events,report_sha256:String::new()};
 report.report_sha256=sha(&report)?;Ok(report)
}
