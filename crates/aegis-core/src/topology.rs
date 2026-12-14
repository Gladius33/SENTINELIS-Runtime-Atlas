//! Conservative host-side topology projection. PIDs and TIDs are snapshot-local.
use crate::model::{Facet,Node,Relation,Snapshot};
use serde::Serialize;
use sha2::{Digest,Sha256};
use std::collections::{BTreeMap,BTreeSet};

#[derive(Debug,Clone,Serialize)]
pub struct Source { pub section:String,pub line:usize }
#[derive(Debug,Clone,Serialize)]
pub struct Annotation { pub id:String,pub attributes:BTreeMap<String,String>,pub sources:Vec<Source> }
#[derive(Debug,Serialize)]
pub struct Topology {pub source_snapshot_sha256:String,pub graph:Snapshot,pub annotations:Vec<Annotation>,pub warnings:Vec<String>}
fn number(s:&str)->Option<u32>{s.parse::<u32>().ok()}
fn source(section:&str,line:usize)->Source{Source{section:section.into(),line}}
fn attrs(pairs:&[(&str,&str)])->BTreeMap<String,String>{pairs.iter().map(|(k,v)|(k.to_string(),v.to_string())).collect()}
fn section<'a>(s:&'a Snapshot,id:&str)->Option<&'a str>{s.sections.iter().find(|x|x.id==id&&x.exit_code==0).map(|x|x.output.as_str())}
fn add_node(g:&mut Snapshot,seen:&mut BTreeSet<String>,id:String,kind:&str,label:String,facet:Facet)->Result<(), &'static str>{
 if !seen.insert(id.clone()){return Ok(());}
 if g.nodes.len()>=10_000{return Err("topology node capacity");}
 g.nodes.push(Node{node_id:id,kind:kind.into(),label,facet});Ok(())
}
fn edge(g:&mut Snapshot,seen:&mut BTreeSet<(String,String,String)>,a:String,b:String,kind:&str,facet:Facet)->Result<(), &'static str>{
 if !seen.insert((a.clone(),b.clone(),kind.into())){return Ok(());}
 if g.relations.len()>=20_000{return Err("topology edge capacity");}
 g.relations.push(Relation{source_id:a,target_id:b,kind:kind.into(),facet});Ok(())
}
fn annotation(id:String,attributes:BTreeMap<String,String>,section:&str,line:usize)->Annotation{Annotation{id,attributes,sources:vec![source(section,line)]}}
fn edge_id(a:&str,b:&str,k:&str)->String{format!("edge:{a}|{k}|{b}")}
fn digest(s:&Snapshot)->Result<String,&'static str>{let bytes=serde_json::to_vec(s).map_err(|_|"snapshot serialization")?;Ok(format!("{:x}",Sha256::digest(bytes)))}
pub fn project(s:&Snapshot)->Result<Topology,&'static str>{
 s.validate()?;
 // Imported inventory is untrusted. Reconstruct topology from successful raw probes, never
 // promote imported graph nodes/edges into newly derived observations.
 let mut g=Snapshot{schema:s.schema.clone(),target:s.target.clone(),nodes:vec![],relations:vec![],sections:s.sections.clone()};
 let mut ids=BTreeSet::new();let mut edges=BTreeSet::new();let mut ann=Vec::new();
 let mut warnings=vec!["Non-atomic observations; PID/TID continuity is not established.".into(),"Abilities and other unparsed probes remain raw evidence; no complete IPC or privilege graph claimed.".into()];
 add_node(&mut g,&mut ids,"target".into(),"target",s.target.clone(),Facet::Observed)?;
 if let Some(raw)=section(s,"system_info"){
  for (i,line) in raw.lines().enumerate(){if let Some((_,boot))=line.split_once("BootTime:"){let boot=boot.trim();if !boot.is_empty()&&boot.len()<=256{ann.push(annotation("target".into(),attrs(&[("boot_time_reported",boot),("identity_scope","endpoint_and_boot_hint_only")]),"system_info",i+1));break;}}}
 }
 for sec in &s.sections{
  let id=format!("probe:{}",sec.id);
  add_node(&mut g,&mut ids,id.clone(),"section",sec.id.clone(),if sec.exit_code==0{Facet::Observed}else{Facet::Unknown})?;
  edge(&mut g,&mut edges,"target".into(),id.clone(),"collected",Facet::Observed)?;
  ann.push(annotation(id,attrs(&[("exit_code",&sec.exit_code.to_string())]),&sec.id,0));
 }
 let mut processes=BTreeMap::new();let mut conflicts=BTreeSet::new();
 if let Some(raw)=section(s,"processes"){
  for (i,line) in raw.lines().enumerate(){
   let line=line.trim();let Some((p,name))=line.split_once(char::is_whitespace) else{continue};
   let Some(pid)=number(p) else{continue};let name=name.trim();
   if name.is_empty()||name.len()>512{continue;}
   if let Some((old,_))=processes.get(&pid){if *old!=name{conflicts.insert(pid);}}
   else{processes.insert(pid,(name,i+1));}
  }
 }
 for (pid,(name,line)) in &processes{
  if conflicts.contains(pid){continue;}
  let id=format!("pid:{pid}");
  add_node(&mut g,&mut ids,id.clone(),"process",name.to_string(),Facet::Observed)?;
  edge(&mut g,&mut edges,"target".into(),id.clone(),"observed_process",Facet::Observed)?;
  ann.push(annotation(id.clone(),attrs(&[("pid",&pid.to_string()),("identity_scope","snapshot_only")]),"processes",*line));
  ann.push(annotation(edge_id("target",&id,"observed_process"),BTreeMap::new(),"processes",*line));
 }
 if !conflicts.is_empty(){warnings.push("Conflicting PID rows excluded.".into());}
 let mut family=BTreeMap::new();let mut bad_family=BTreeSet::new();
 if let Some(raw)=section(s,"family"){
  for (i,line) in raw.lines().enumerate(){
   let fields:Vec<_>=line.split_whitespace().collect();
   if fields.len()<6{continue;}
   let (Some(pid),Some(parent),Some(uid),Some(euid))=(number(fields[0]),number(fields[1]),number(fields[2]),number(fields[3]))else{continue};
   if !ids.contains(&format!("pid:{pid}")){continue;}
   let start=fields[5..].join(" ");
   if start.len()>256||fields[4].len()>128{continue;}
   let data=(parent,uid,euid,fields[4].to_string(),start);
   if let Some((prev,_))=family.get(&pid){if prev!=&data{bad_family.insert(pid);}}
   else{family.insert(pid,(data,i+1));}
  }
 }
 for (pid,((parent,uid,euid,security,start),line)) in family{
  if bad_family.contains(&pid){continue;}
  let id=format!("pid:{pid}");
  if let Some(a)=ann.iter_mut().find(|a|a.id==id){
   a.attributes.extend(attrs(&[("parent_pid",&parent.to_string()),("uid",&uid.to_string()),("euid",&euid.to_string()),("security_type_reported",&security),("start_reported",&start),("identity_scope","snapshot_only_start_hint")]));
   a.sources.push(source("family",line));
  }
  let parent_id=format!("pid:{parent}");
  if parent!=pid&&ids.contains(&parent_id){
   edge(&mut g,&mut edges,parent_id.clone(),id.clone(),"reported_parent",Facet::Inferred)?;
   ann.push(annotation(edge_id(&parent_id,&id,"reported_parent"),BTreeMap::new(),"family",line));
  }
 }
 if !bad_family.is_empty(){warnings.push("Conflicting family rows excluded.".into());}
 let mut thread_rows=BTreeMap::new();let mut bad_threads=BTreeSet::new();
 if let Some(raw)=section(s,"threads"){
  for (i,line) in raw.lines().enumerate(){
   let p:Vec<_>=line.split_whitespace().collect();if p.len()<4{continue;}
   let (Some(pid),Some(tid))=(number(p[0]),number(p[1]))else{continue};
   if tid==0||!ids.contains(&format!("pid:{pid}")){continue;}
   let Some(policy)=p[2].chars().last()else{continue};
   if !matches!(policy,'f'|'r'|'s'|'o')||number(&p[2][..p[2].len()-1]).is_none(){continue;}
   if !p[3].bytes().all(|b|b.is_ascii_uppercase()||b==b'_'){continue;}
   let data=(p[2].to_string(),p[3].to_string(),p.get(4).and_then(|v|number(v)));
   if let Some((prev,_))=thread_rows.get(&(pid,tid)){if prev!=&data{bad_threads.insert((pid,tid));}}
   else{thread_rows.insert((pid,tid),(data,i+1));}
  }
 }
 for ((pid,tid),((priority,state,blocked),line)) in thread_rows{
  if bad_threads.contains(&(pid,tid)){continue;}
  let owner=format!("pid:{pid}");let id=format!("thread:{pid}:{tid}");
  add_node(&mut g,&mut ids,id.clone(),"thread",format!("PID {pid} / TID {tid}"),Facet::Observed)?;
  edge(&mut g,&mut edges,owner.clone(),id.clone(),"reported_thread",Facet::Inferred)?;
  ann.push(annotation(id.clone(),attrs(&[("priority_policy",&priority),("state",&state),("identity_scope","snapshot_only")]),"threads",line));
  ann.push(annotation(edge_id(&owner,&id,"reported_thread"),BTreeMap::new(),"threads",line));
  if let Some(b)=blocked{
   if state=="RECEIVE"{
    let ch=format!("channel:{pid}:{b}");
    add_node(&mut g,&mut ids,ch.clone(),"channel",format!("PID {pid} / CHID {b}"),Facet::Observed)?;
    if !ann.iter().any(|a|a.id==ch){ann.push(annotation(ch.clone(),attrs(&[("chid",&b.to_string()),("scope","receive_wait_observation")]),"threads",line));}
    edge(&mut g,&mut edges,id.clone(),ch.clone(),"receive_wait",Facet::Observed)?;
    ann.push(annotation(edge_id(&id,&ch,"receive_wait"),BTreeMap::new(),"threads",line));
   }else if matches!(state.as_str(),"SEND"|"REPLY"){
    let peer=format!("pid:{b}");
    if ids.contains(&peer){
     let kind=if state=="SEND"{"send_wait"}else{"reply_wait"};
     edge(&mut g,&mut edges,id.clone(),peer.clone(),kind,Facet::Inferred)?;
     ann.push(annotation(edge_id(&id,&peer,kind),attrs(&[("scope","reported_peer_pid_not_permanent_dependency")]),"threads",line));
    }else{warnings.push(format!("Blocked peer PID {b} not in process snapshot."));}
   }
  }
 }
 if !bad_threads.is_empty(){warnings.push("Conflicting thread rows excluded.".into());}
 let mut resource_rows:BTreeMap<String,String>=BTreeMap::new();let mut resource_conflicts=BTreeSet::new();
 // Channel and fd layouts follow the QNX developer example; unknown lines are not guessed.
 if let Some(raw)=section(s,"channels"){
  let mut owner=None;
  let mut decoded=0;
  for (i,line) in raw.lines().enumerate(){
   let p:Vec<_>=line.split_whitespace().collect();
   if p.len()==3 && number(p[0]).is_some() && number(p[1]).is_some(){
    owner=number(p[0]).filter(|pid|ids.contains(&format!("pid:{pid}")));continue;
   }
   if p.len()!=13||p[1]!="flags"||p[3]!="PulseQ"||p[5]!="SendQ"||p[7]!="ReceiveQ"||p[9]!="ReplyQ"||p[11]!="Type" {owner=None;continue;}
   let Some(pid)=owner else{continue};
   let Some(hex)=p[0].strip_suffix(':')else{owner=None;continue};
   if hex.len()!=8||p[2].len()!=8||u32::from_str_radix(p[2],16).is_err()||[4,6,8,10].iter().any(|&j|number(p[j]).is_none())||p[12].len()>128{owner=None;continue;}
   let Ok(chid)=u32::from_str_radix(hex,16)else{owner=None;continue};
   let id=format!("channel:{pid}:{chid}");let parent=format!("pid:{pid}");
   let row=p.join(" ");if let Some(previous)=resource_rows.get(&id){if previous!=&row{resource_conflicts.insert(id.clone());}continue;}resource_rows.insert(id.clone(),row);
   add_node(&mut g,&mut ids,id.clone(),"channel",format!("PID {pid} / CHID {chid}"),Facet::Observed)?;
   edge(&mut g,&mut edges,parent.clone(),id.clone(),"reported_channel",Facet::Inferred)?;
   let values=attrs(&[("flags_hex",p[2]),("pulse_queue",p[4]),("send_queue",p[6]),("receive_queue",p[8]),("reply_queue",p[10]),("security_type_reported",p[12])]);
   if let Some(a)=ann.iter_mut().find(|a|a.id==id){a.attributes.extend(values);a.sources.push(source("channels",i+1));}
   else{ann.push(annotation(id.clone(),values,"channels",i+1));}
   ann.push(annotation(edge_id(&parent,&id,"reported_channel"),BTreeMap::new(),"channels",i+1));decoded+=1;
  }
  if decoded==0{warnings.push("Channel probe succeeded but no recognized channel rows decoded.".into());}
 }
 if let Some(raw)=section(s,"files"){
  let mut owner=None;
  let mut decoded=0;
  for (i,line) in raw.lines().enumerate(){
   let p:Vec<_>=line.split_whitespace().collect();
   if p.len()==2&&number(p[0]).is_some()&&number(p[1]).is_none(){
    owner=number(p[0]).filter(|pid|ids.contains(&format!("pid:{pid}")));continue;
   }
   if p.len()<3{owner=None;continue;}
   let Some(pid)=owner else{continue};
   let side=p[0].ends_with('s');
   let fd=number(p[0].strip_suffix('s').unwrap_or(p[0]));let server=number(p[1]);
   let (Some(fd),Some(server))=(fd,server)else{owner=None;continue};
   let mut values=attrs(&[("descriptor",p[0]),("server_pid_reported",p[1])]);
   let mut chid=None;
   if p.len()==3&&p[2].starts_with('<'){
    if let Some((name,c))=p[2].rsplit_once(">:"){if name.len()>1{chid=number(c);}}
    if chid.is_none(){owner=None;continue;}
   }else if p.len()>=5&&matches!(p[2],"rw"|"r-"|"-w"|"--")&&p[3].parse::<i64>().is_ok(){
    let path=p[4..].join(" ");if path.len()>512||!path.starts_with('/'){owner=None;continue;}
    values.extend(attrs(&[("open_flags",p[2]),("offset",p[3]),("path_reported",&path)]));
   }else{owner=None;continue;}
   let id=format!("descriptor:{pid}:{fd}{}",if side{"s"}else{""});let parent=format!("pid:{pid}");
   let row=p.join(" ");if let Some(previous)=resource_rows.get(&id){if previous!=&row{resource_conflicts.insert(id.clone());}continue;}resource_rows.insert(id.clone(),row);
   add_node(&mut g,&mut ids,id.clone(),"resource",format!("PID {pid} / {}",p[0]),Facet::Observed)?;
   edge(&mut g,&mut edges,parent.clone(),id.clone(),"reported_descriptor",Facet::Inferred)?;
   ann.push(annotation(id.clone(),values,"files",i+1));
   ann.push(annotation(edge_id(&parent,&id,"reported_descriptor"),BTreeMap::new(),"files",i+1));
   let peer=format!("pid:{server}");
   if ids.contains(&peer){edge(&mut g,&mut edges,id.clone(),peer.clone(),"reported_connection",Facet::Inferred)?;ann.push(annotation(edge_id(&id,&peer,"reported_connection"),BTreeMap::new(),"files",i+1));}
   if let Some(c)=chid{let channel=format!("channel:{server}:{c}");if ids.contains(&channel){edge(&mut g,&mut edges,id.clone(),channel.clone(),"reported_channel_connection",Facet::Inferred)?;ann.push(annotation(edge_id(&id,&channel,"reported_channel_connection"),BTreeMap::new(),"files",i+1));}}
   decoded+=1;
  }
  if decoded==0{warnings.push("File probe succeeded but no recognized descriptor rows decoded.".into());}
 }
 if !resource_conflicts.is_empty(){
  let mut removed_annotations=resource_conflicts.clone();
  for e in &g.relations{if resource_conflicts.contains(&e.source_id)||resource_conflicts.contains(&e.target_id){removed_annotations.insert(edge_id(&e.source_id,&e.target_id,&e.kind));}}
  g.nodes.retain(|n|!resource_conflicts.contains(&n.node_id));
  g.relations.retain(|e|!resource_conflicts.contains(&e.source_id)&&!resource_conflicts.contains(&e.target_id));
  ann.retain(|a|!removed_annotations.contains(&a.id));
  warnings.push("Conflicting channel or descriptor reports excluded.".into());
 }
 // Source sections are always retained, including failed probes.
 g.validate()?;
 Ok(Topology{source_snapshot_sha256:digest(s)?,graph:g,annotations:ann,warnings})
}

#[derive(Debug,Serialize)]
pub struct Change{pub id:String,pub kind:String,pub before:Option<String>,pub after:Option<String>}
#[derive(Debug,Serialize)]
pub struct Diff{pub target:String,pub before_sha256:String,pub after_sha256:String,pub changes:Vec<Change>,pub warnings:Vec<String>}
pub fn compare(a:&Snapshot,b:&Snapshot)->Result<Diff,&'static str>{
 if a.target!=b.target{return Err("different target labels; comparison refused");}
 let x=project(a)?;let y=project(b)?;
 let mut changes=Vec::new();
 let left:BTreeMap<_,_>=x.graph.nodes.iter().filter(|n|n.kind!="section"&&n.kind!="target").map(|n|(n.node_id.as_str(),n)).collect();
 let right:BTreeMap<_,_>=y.graph.nodes.iter().filter(|n|n.kind!="section"&&n.kind!="target").map(|n|(n.node_id.as_str(),n)).collect();
 let ax:BTreeMap<_,_>=x.annotations.iter().map(|v|(v.id.as_str(),&v.attributes)).collect();
 let ay:BTreeMap<_,_>=y.annotations.iter().map(|v|(v.id.as_str(),&v.attributes)).collect();
 for id in left.keys().chain(right.keys()).copied().collect::<BTreeSet<_>>(){
  let l=left.get(id);let r=right.get(id);
  let kind=match(l,r){
   (None,Some(_))=>"newly_observed",
   (Some(_),None)=>"not_reobserved",
   (Some(l),Some(r))=>if l.label!=r.label||ax.get(id)!=ay.get(id){"reported_change_identity_unverified"}else{"same_slot_identity_unverified"},
   _=>continue
  };
  changes.push(Change{id:id.into(),kind:kind.into(),before:l.map(|n|n.label.clone()),after:r.map(|n|n.label.clone())});
 }
 let ex:BTreeSet<_>=x.graph.relations.iter().map(|e|edge_id(&e.source_id,&e.target_id,&e.kind)).collect();
 let ey:BTreeSet<_>=y.graph.relations.iter().map(|e|edge_id(&e.source_id,&e.target_id,&e.kind)).collect();
 for id in ex.difference(&ey){changes.push(Change{id:id.clone(),kind:"relation_not_reobserved".into(),before:Some(id.clone()),after:None});}
 for id in ey.difference(&ex){changes.push(Change{id:id.clone(),kind:"relation_newly_observed".into(),before:None,after:Some(id.clone())});}
 let mut warnings=vec!["Same endpoint label does not prove same machine or boot; PID/TID reuse and missing visibility prevent lifecycle claims. Missing is not terminated.".into()];
 if let (Some(l),Some(r))=(ax.get("target").and_then(|v|v.get("boot_time_reported")),ay.get("target").and_then(|v|v.get("boot_time_reported"))){if l!=r{warnings.push("Reported boot time differs; do not correlate incarnations.".into());}}
 Ok(Diff{target:a.target.clone(),before_sha256:x.source_snapshot_sha256,after_sha256:y.source_snapshot_sha256,changes,warnings})
}
#[cfg(test)]
mod tests{
 use super::*;use crate::model::Section;
 fn fixture()->Snapshot{Snapshot{schema:"aegis.inventory/v1".into(),target:"fixture@lab:22".into(),nodes:vec![],relations:vec![],sections:vec![
 Section{id:"processes".into(),exit_code:0,output:"1 kernel\n42 client\n43 server".into()},
 Section{id:"family".into(),exit_code:0,output:"42 1 100 100 user Nov 30 12:00\n43 1 0 0 system Nov 30 12:01".into()},
 Section{id:"threads".into(),exit_code:0,output:"42 1 10r SEND 43\n43 1 20f RECEIVE 7\n43 2 20f READY 2".into()}]}}
 #[test]fn projection(){let t=project(&fixture()).unwrap();assert!(t.graph.nodes.iter().any(|n|n.node_id=="channel:43:7"));assert!(t.graph.relations.iter().any(|e|e.kind=="send_wait"&&matches!(e.facet,Facet::Inferred)));assert!(t.graph.relations.iter().any(|e|e.kind=="receive_wait"&&matches!(e.facet,Facet::Observed)));assert_eq!(t.annotations.iter().find(|a|a.id=="pid:43").unwrap().attributes["euid"],"0");}
 #[test]fn conflict_and_failure(){let mut s=fixture();s.sections[0].output.push_str("\n42 different");s.sections[2].exit_code=1;let t=project(&s).unwrap();assert!(!t.graph.nodes.iter().any(|n|n.node_id=="pid:42"||n.kind=="thread"));}
 #[test]fn documented_channel_and_descriptor_shapes(){
 let mut s=fixture();
 s.sections.push(Section{id:"channels".into(),exit_code:0,output:"pid tid name\n43 1 server\n00000007: flags 00000000 PulseQ 0 SendQ 0 ReceiveQ 1 ReplyQ 0 Type -\n00000008: flags 00000000 PulseQ 0 SendQ 0 ReceiveQ 0 ReplyQ 0 Type -".into()});
 s.sections.push(Section{id:"files".into(),exit_code:0,output:"pid name\n42 client\n0 43 rw 0 /dev/example\n1s 43 <server>:7\ninvalid row\n2 43 rw 0 /dev/ignored".into()});
 let t=project(&s).unwrap();
 assert!(t.graph.nodes.iter().any(|n|n.node_id=="channel:43:8"));
 assert!(t.graph.relations.iter().any(|e|e.kind=="reported_channel_connection"&&e.target_id=="channel:43:7"));
 assert!(t.graph.nodes.iter().any(|n|n.node_id=="descriptor:42:0"));
 assert!(!t.graph.nodes.iter().any(|n|n.node_id=="descriptor:42:2"));
 }
 #[test]fn conflicting_resource_rows_are_not_authority(){
 let mut s=fixture();
 s.sections.push(Section{id:"channels".into(),exit_code:0,output:"43 1 server\n00000007: flags 00000000 PulseQ 0 SendQ 0 ReceiveQ 1 ReplyQ 0 Type -\n00000007: flags 00000000 PulseQ 1 SendQ 0 ReceiveQ 1 ReplyQ 0 Type -".into()});
 let t=project(&s).unwrap();
 assert!(!t.graph.nodes.iter().any(|n|n.node_id=="channel:43:7"));
 assert_eq!(t.source_snapshot_sha256.len(),64);
 assert_eq!(t.source_snapshot_sha256,project(&s).unwrap().source_snapshot_sha256);
 }
 #[test]fn no_lifecycle_claim(){let a=fixture();let mut b=fixture();b.sections[0].output="1 kernel\n42 changed".into();let d=compare(&a,&b).unwrap();assert!(d.changes.iter().any(|c|c.id=="pid:43"&&c.kind=="not_reobserved"));assert!(d.changes.iter().any(|c|c.id=="pid:42"&&c.kind=="reported_change_identity_unverified"));b.target="other".into();assert!(compare(&a,&b).is_err());}
}
