use serde::{Deserialize,Serialize};
use std::collections::BTreeSet;
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Facet{Observed,Declared,Inferred,Unknown}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Node{pub node_id:String,pub kind:String,pub label:String,pub facet:Facet}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Relation{pub source_id:String,pub target_id:String,pub kind:String,pub facet:Facet}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Section{pub id:String,pub exit_code:u8,pub output:String}
#[derive(Debug,Clone,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Snapshot{pub schema:String,pub target:String,pub nodes:Vec<Node>,pub relations:Vec<Relation>,pub sections:Vec<Section>}
fn bounded(s:&str,n:usize)->bool{!s.trim().is_empty()&&s.len()<=n}
impl Snapshot{
 pub fn validate(&self)->Result<(), &'static str>{
  if self.schema!="aegis.inventory/v1"||!bounded(&self.target,256)||self.nodes.len()>10_000||self.relations.len()>20_000||self.sections.len()>64{return Err("invalid snapshot");}
  let mut ids=BTreeSet::new();
  for n in &self.nodes{if !bounded(&n.node_id,256)||!bounded(&n.kind,128)||!bounded(&n.label,512)||!ids.insert(n.node_id.as_str()){return Err("invalid node");}}
  let mut edges=BTreeSet::new();
  for e in &self.relations{if !ids.contains(e.source_id.as_str())||!ids.contains(e.target_id.as_str())||!bounded(&e.kind,128)||!edges.insert((&e.source_id,&e.target_id,&e.kind)){return Err("invalid edge");}}
  let mut sections=BTreeSet::new();
  for s in &self.sections{if !bounded(&s.id,128)||s.output.len()>262144||!sections.insert(&s.id){return Err("invalid section");}}
  Ok(())
 }
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test] fn rejects_dangling_edge(){
 let mut s=Snapshot{schema:"aegis.inventory/v1".into(),target:"lab".into(),nodes:vec![],relations:vec![],sections:vec![]};
 assert!(s.validate().is_ok());
 s.relations.push(Relation{source_id:"a".into(),target_id:"b".into(),kind:"ipc".into(),facet:Facet::Observed});
 assert!(s.validate().is_err());
 }
}
