//! Line-oriented AEGIS language. All semantic validation uses the existing workflow IR.
use crate::{workflow::{Workflow,Task,SubjectSpec,Selector,Dependency,Condition,Action,Outcome},subject::{Status,Semantic}};
use std::collections::{BTreeMap,BTreeSet};
use serde::Serialize;

fn tokens(line:&str)->Result<Vec<String>,String>{
 let mut out=Vec::new();let mut rest=line.trim_start();
 while !rest.is_empty()&&!rest.starts_with('#'){
  if out.len()>=270{return Err("too many tokens".into());}
  if rest.starts_with('"'){
   let mut escaped=false;let mut end=None;
   for (i,c) in rest.char_indices().skip(1){if escaped{escaped=false;continue;}if c=='\\'{escaped=true;}else if c=='"'{end=Some(i+1);break;}}
   let end=end.ok_or("unterminated string")?;
   out.push(serde_json::from_str::<String>(&rest[..end]).map_err(|e|e.to_string())?);
   rest=&rest[end..];
   if !rest.is_empty()&&!rest.starts_with(char::is_whitespace)&&!rest.starts_with('#'){return Err("missing token separator".into());}
  }else{
   let end=rest.find(char::is_whitespace).unwrap_or(rest.len());
   let word=&rest[..end];
   if !word.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.:-".contains(&b)){return Err("invalid bare token".into());}
   out.push(word.into());rest=&rest[end..];
  }
  rest=rest.trim_start();
 }
 Ok(out)
}
fn parse_num<T:std::str::FromStr>(s:&str)->Result<T,String>{
 if s.is_empty()||!s.bytes().all(|b|b.is_ascii_digit()){return Err("expected unsigned integer".into());}
 s.parse().map_err(|_|"invalid integer".into())
}
fn status(s:&str)->Result<Status,String>{serde_json::from_value(serde_json::Value::String(s.into())).map_err(|_|"invalid status".into())}
fn semantic(s:&str)->Result<Semantic,String>{serde_json::from_value(serde_json::Value::String(s.into())).map_err(|_|"invalid semantic result".into())}
fn outcome(s:&str,v:&str,d:&str)->Result<Outcome,String>{Ok(Outcome{status:status(s)?,semantic:semantic(v)?,duration_ms:parse_num(d)?})}
fn task<'a>(w:&'a mut Workflow,id:&str)->Result<&'a mut Task,String>{w.tasks.iter_mut().find(|t|t.id==id).ok_or("task must be declared first".into())}
fn subject<'a>(w:&'a mut Workflow,id:&str)->Result<&'a mut SubjectSpec,String>{w.subjects.iter_mut().find(|s|s.id==id).ok_or("subject must be declared first".into())}
pub fn compile(text:&str)->Result<Workflow,String>{
 if text.len()>262144{return Err("source too large".into());}
 let mut w=Workflow{schema:"aegis.workflow/v1".into(),run_id:String::new(),source_snapshot_sha256:None,parallelism:0,subjects:vec![],tasks:vec![]};
 let mut header=false;let mut actions=BTreeSet::new();
 for (i,line) in text.lines().enumerate(){
  let result=(||->Result<(),String>{
   let raw=tokens(line)?;let v:Vec<&str>=raw.iter().map(String::as_str).collect();
   if v.is_empty(){return Ok(());}
   if !header{
    if let ["workflow",name,"parallel",p]=v.as_slice(){w.run_id=(*name).into();w.parallelism=parse_num(p)?;header=true;return Ok(());}
    return Err("expected workflow header".into());
   }
   match v.as_slice(){
    ["source",digest]=>{if w.source_snapshot_sha256.replace((*digest).into()).is_some(){return Err("duplicate source".into());}}
    ["subject",name,"kind",kind]=>{if w.subjects.len()>=256||w.subjects.iter().any(|s|s.id==*name){return Err("duplicate or excessive subject".into());}w.subjects.push(SubjectSpec{id:(*name).into(),kind:(*kind).into(),attributes:BTreeMap::new()});}
    ["attribute",name,k,value]=>{let s=subject(&mut w,name)?;if s.attributes.len()>=32||s.attributes.insert((*k).into(),(*value).into()).is_some(){return Err("duplicate or excessive attribute".into());}}
    ["task",name,"timeout",ms,"retries",r, "select",selector,tail @ ..]=>{
     if w.tasks.len()>=32||w.tasks.iter().any(|t|t.id==*name){return Err("duplicate or excessive task".into());}
     let selector=match (*selector,tail){("all",[])=>Selector::All,("kind",[kind])=>Selector::Kind{kind:(*kind).into()},("ids",ids) if !ids.is_empty()=>Selector::Ids{ids:ids.iter().map(|x|(*x).into()).collect()},_=>return Err("invalid selector syntax".into())};
     w.tasks.push(Task{id:(*name).into(),selector,after:vec![],condition:None,action:Action::Noop{duration_ms:0},timeout_ms:parse_num(ms)?,retries:parse_num(r)?});
    }
    ["after",name,parent,st,sem]=>{let t=task(&mut w,name)?;if t.after.len()>=32{return Err("too many dependencies".into());}t.after.push(Dependency{task:(*parent).into(),status:status(st)?,semantic:if *sem=="any"{None}else{Some(semantic(sem)?)}});}
    ["when",name,key,value]=>{let t=task(&mut w,name)?;if t.condition.replace(Condition{attribute:(*key).into(),equals:(*value).into()}).is_some(){return Err("duplicate condition".into());}}
    ["action",name,kind,args @ ..]=>{
     let t=task(&mut w,name)?;
     if !actions.insert((*name).to_string()){return Err("duplicate action".into());}
     t.action=match (*kind,args){
      ("noop",[ms])=>Action::Noop{duration_ms:parse_num(ms)?},
      ("check",[key,value,ms])=>Action::Check{attribute:(*key).into(),equals:(*value).into(),duration_ms:parse_num(ms)?},
      ("simulate",[st,sem,ms])=>Action::Simulate{default:outcome(st,sem,ms)?,overrides:BTreeMap::new()},
      _=>return Err("invalid action syntax".into())
     };
    }
    ["override",name,s,st,sem,ms]=>{
     if !actions.contains(*name){return Err("declare simulate action before override".into());}
     let t=task(&mut w,name)?;
     if let Action::Simulate{overrides,..}=&mut t.action{let row=overrides.entry((*s).into()).or_default();if row.len()>=3{return Err("too many override attempts".into());}row.push(outcome(st,sem,ms)?);}
     else{return Err("override requires simulate action".into());}
    }
    _=>return Err("unknown statement or invalid arity".into())
   }
   Ok(())
  })();
  result.map_err(|e|format!("line {}: {e}",i+1))?;
 }
 if !header||actions.len()!=w.tasks.len(){return Err("missing workflow or explicit task action".into());}
 w.validate()?;Ok(w)
}
fn q(s:&str)->String{serde_json::to_string(s).expect("string serializable")}
fn enum_name<T:Serialize>(v:&T)->String{serde_json::to_value(v).expect("enum serializable").as_str().expect("string enum").into()}
fn o(v:&Outcome)->String{format!("{} {} {}",enum_name(&v.status),enum_name(&v.semantic),v.duration_ms)}
pub fn format(w:&Workflow)->Result<String,String>{
 w.validate()?;
 let mut lines=vec![format!("workflow {} parallel {}",q(&w.run_id),w.parallelism)];
 if let Some(h)=&w.source_snapshot_sha256{lines.push(format!("source {}",q(h)));}
 for s in &w.subjects{
  lines.push(format!("subject {} kind {}",q(&s.id),q(&s.kind)));
  for (k,v) in &s.attributes{lines.push(format!("attribute {} {} {}",q(&s.id),q(k),q(v)));}
 }
 for t in &w.tasks{
  let sel=match &t.selector{Selector::All=>"all".into(),Selector::Kind{kind}=>format!("kind {}",q(kind)),Selector::Ids{ids}=>format!("ids {}",ids.iter().map(|x|q(x)).collect::<Vec<_>>().join(" "))};
  let name=q(&t.id);
  lines.push(format!("task {name} timeout {} retries {} select {sel}",t.timeout_ms,t.retries));
  for d in &t.after{lines.push(format!("after {name} {} {} {}",q(&d.task),enum_name(&d.status),d.semantic.as_ref().map(enum_name).unwrap_or("any".into())));}
  if let Some(c)=&t.condition{lines.push(format!("when {name} {} {}",q(&c.attribute),q(&c.equals)));}
  match &t.action{
   Action::Noop{duration_ms}=>lines.push(format!("action {name} noop {duration_ms}")),
   Action::Check{attribute,equals,duration_ms}=>lines.push(format!("action {name} check {} {} {duration_ms}",q(attribute),q(equals))),
   Action::Simulate{default,overrides}=>{lines.push(format!("action {name} simulate {}",o(default)));for (s,rows) in overrides{for row in rows{lines.push(format!("override {name} {} {}",q(s),o(row)));}}}
  }
 }
 let result=lines.join("\n")+"\n";
 if result.len()>262144{return Err("formatted source too large".into());}
 Ok(result)
}
#[derive(Serialize)]
pub struct Analysis{pub workflow:Workflow,pub source:String,pub warnings:Vec<String>,pub task_order:Vec<String>,pub max_attempts:usize}
pub fn analyze(w:Workflow)->Result<Analysis,String>{
 let order=w.validate()?;
 let mut warnings=Vec::new();let mut max_attempts=0usize;
 let selected=|t:&Task,s:&SubjectSpec|match &t.selector{Selector::All=>true,Selector::Ids{ids}=>ids.contains(&s.id),Selector::Kind{kind}=>kind==&s.kind};
 for t in &w.tasks{
  let matches:Vec<_>=w.subjects.iter().filter(|s|selected(t,s)).collect();
  max_attempts+=matches.len()*(usize::from(t.retries)+1);
  if matches.is_empty(){warnings.push(format!("{}: selector matches no subjects",t.id));}
  if let Some(c)=&t.condition{if matches.iter().any(|s|!s.attributes.contains_key(&c.attribute)){warnings.push(format!("{}: condition attribute missing on selected subject",t.id));}}
  for d in &t.after{
   let parent=w.tasks.iter().find(|x|x.id==d.task).expect("validated");
   if matches.iter().any(|s|!selected(parent,s)){warnings.push(format!("{}: dependency {} does not select every downstream subject",t.id,d.task));}
  }
 }
 let source=format(&w)?;let task_order=order.into_iter().map(|i|w.tasks[i].id.clone()).collect();
 Ok(Analysis{workflow:w,source,warnings,task_order,max_attempts})
}
