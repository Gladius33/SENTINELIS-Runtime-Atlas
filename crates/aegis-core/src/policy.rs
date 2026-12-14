//! Explicit channel-connect intent; output is a staging fragment, not a complete QNX policy.
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet,VecDeque};
use sha2::{Digest,Sha256};
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TypeBinding{pub subject:String,pub security_type:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pair{pub from:String,pub to:String}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Policy{pub schema:String,pub types:Vec<TypeBinding>,pub allow:Vec<Pair>,pub forbid:Vec<Pair>,pub no_path:Vec<Pair>}
#[derive(Debug,Serialize)]
pub struct Staging{pub mode:String,pub intent:Policy,pub source:String,pub intent_sha256:String,pub fragment:String,pub fragment_sha256:String,pub warnings:Vec<String>,pub bindings:Vec<TypeBinding>,pub explicit_edges:usize}
fn type_name(s:&str)->bool{
 // Only fresh project-owned names; never emit QNX reserved/default or wildcard types.
 s.starts_with("aegis_")&&s.len()>6&&s.len()<=63&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b==b'_')
}
fn subject(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.:-".contains(&b))}
fn pairs<'a>(rows:&'a [Pair],types:&BTreeMap<&str,&str>)->Result<BTreeSet<(&'a str,&'a str)>,String>{
 if rows.len()>4096{return Err("rule capacity".into());}
 let mut seen=BTreeSet::new();
 for p in rows{if !types.contains_key(p.from.as_str())||!types.contains_key(p.to.as_str())||!seen.insert((p.from.as_str(),p.to.as_str())){return Err("unknown endpoint or duplicate rule".into());}}
 Ok(seen)
}
fn path<'a>(edges:&BTreeMap<&'a str,Vec<&'a str>>,a:&'a str,b:&str)->Option<Vec<&'a str>>{
 let mut q=VecDeque::from([vec![a]]);let mut visited=BTreeSet::from([a]);
 while let Some(p)=q.pop_front(){
  let current=*p.last().expect("nonempty path");
  if let Some(neighbors)=edges.get(current){for &y in neighbors{if y==b{let mut next=p.clone();next.push(y);return Some(next);}if visited.insert(y){let mut next=p.clone();next.push(y);q.push_back(next);}}}
 }None
}
pub fn stage(p:&Policy)->Result<Staging,String>{
 if p.schema!="aegis.channel-policy/v1"||p.types.is_empty()||p.types.len()>128{return Err("policy bounds".into());}
 let mut types=BTreeMap::new();let mut names=BTreeSet::new();
 for t in &p.types{
  if !subject(&t.subject)||!type_name(&t.security_type)||types.insert(t.subject.as_str(),t.security_type.as_str()).is_some()||!names.insert(t.security_type.as_str()){return Err("invalid or duplicate subject/type binding".into());}
 }
 let allow=pairs(&p.allow,&types)?;let forbid=pairs(&p.forbid,&types)?;let no_path=pairs(&p.no_path,&types)?;
 if let Some((a,b))=allow.intersection(&forbid).next(){return Err(format!("explicit allow conflicts with forbid: {a} -> {b}"));}
 let mut adjacency:BTreeMap<&str,Vec<&str>>=BTreeMap::new();for &(a,b) in &allow{adjacency.entry(a).or_default().push(b);}
 for &(a,b) in &no_path{if let Some(witness)=path(&adjacency,a,b){return Err(format!("declared connectivity path violates constraint: {}",witness.join(" -> ")));}}
 let mut fragment=String::from("# AEGIS staging fragment only; not a complete system policy.\n");
 for name in names{fragment.push_str(&format!("type {name};\n"));}
 for (a,b) in &allow{fragment.push_str(&format!("allow {} {}:channel connect;\n",types[a],types[b]));}
 let hash=format!("{:x}",Sha256::digest(fragment.as_bytes()));
 let mut intent=p.clone();intent.types.sort_by(|a,b|a.subject.cmp(&b.subject));
 for rows in [&mut intent.allow,&mut intent.forbid,&mut intent.no_path]{rows.sort_by(|a,b|(&a.from,&a.to).cmp(&(&b.from,&b.to)));}
 let source=canonical_source(&intent);
 let intent_sha256=format!("{:x}",Sha256::digest(source.as_bytes()));
 Ok(Staging{mode:"review_only".into(),bindings:intent.types.clone(),intent,source,intent_sha256,fragment,fragment_sha256:hash,explicit_edges:allow.len(),warnings:vec![
 "Explicit intent graph only: omitted rules are not proof of kernel denial; base policy, default channels, abilities, inherited privileges and existing connections require review.".into(),
 "No-path is a graph constraint, not proof of indirect information flow or physical safety. Intended mediated paths should use direct forbid, not no-path.".into(),
 "Compile with licensed QNX secpolcompile and validate target types and negative access tests before activation. Never replace the existing system policy with this fragment.".into()]})
}

fn canonical_source(p:&Policy)->String{
 let mut s=String::from("channel-policy v1\n");
 for b in &p.types{s.push_str(&format!("bind {} {}\n",b.subject,b.security_type));}
 for (verb,rows) in [("allow",&p.allow),("forbid",&p.forbid),("no_path",&p.no_path)]{
  for r in rows{s.push_str(&format!("{verb} {} {}\n",r.from,r.to));}
 }
 s
}
/// Strict declaration language. Parsing creates intent only; stage() is the semantic authority.
pub fn compile_source(source:&str)->Result<Staging,String>{
 if source.len()>1_048_576{return Err("policy source too large".into());}
 let mut p=Policy{schema:"aegis.channel-policy/v1".into(),types:vec![],allow:vec![],forbid:vec![],no_path:vec![]};
 let mut header=false;
 for (i,line) in source.lines().enumerate(){
  let line=line.split('#').next().unwrap_or("").trim();
  if line.is_empty(){continue;}
  let mut v=line.split_whitespace();
  let first=v.next().unwrap_or("");
  let result=(||->Result<(),String>{
   if !header{
    if first=="channel-policy"&&v.next()==Some("v1")&&v.next().is_none(){header=true;return Ok(());}
    return Err("expected channel-policy v1 header".into());
   }
   let a=v.next().ok_or("missing first operand")?;
   let b=v.next().ok_or("missing second operand")?;
   if v.next().is_some(){return Err("unexpected operand".into());}
   if first=="bind"{
    if p.types.len()>=128{return Err("binding capacity".into());}
    if !subject(a)||!type_name(b){return Err("invalid subject or security type".into());}
    p.types.push(TypeBinding{subject:a.into(),security_type:b.into()});
   }else{
    let rows=match first{"allow"=>&mut p.allow,"forbid"=>&mut p.forbid,"no_path"=>&mut p.no_path,_=>return Err("unknown policy statement".into())};
    if rows.len()>=4096{return Err("rule capacity".into());}
    if !subject(a)||!subject(b){return Err("invalid endpoint".into());}
    rows.push(Pair{from:a.into(),to:b.into()});
   }
   Ok(())
  })();
  result.map_err(|e|format!("line {}: {e}",i+1))?;
 }
 if !header{return Err("missing policy header".into());}
 stage(&p)
}
