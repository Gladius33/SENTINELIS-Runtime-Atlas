//! Host-side subject result semantics; not a real-time scheduler.
use std::collections::BTreeMap;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Status { Success, Failed, Timeout, Cancelled, Blocked, Unknown }
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Semantic { Positive, Negative, Neutral, NoMatch, Unknown }
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Subject {pub id:String,pub kind:String}
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Record {pub task:String,pub subject:String,pub attempt:u32,pub status:Status,pub semantic:Semantic}
#[derive(Default)]
pub struct Index {records:BTreeMap<(String,String),Record>}
fn valid(s:&str)->bool{!s.trim().is_empty()&&s.len()<=256}
impl Index {
    pub fn publish(&mut self,r:Record)->Result<(), &'static str>{
        if !valid(&r.task)||!valid(&r.subject)||r.attempt==0{return Err("invalid record");}
        let key=(r.task.clone(),r.subject.clone());
        if let Some(old)=self.records.get(&key){if r.attempt<=old.attempt{return Err("stale attempt");}}
        if !self.records.contains_key(&key)&&self.records.len()>=100_000{return Err("capacity");}
        self.records.insert(key,r);Ok(())
    }
    pub fn select(&self,task:&str,status:Status,semantic:Option<Semantic>)->Vec<&Record>{
        self.records.values().filter(|r|r.task==task&&r.status==status&&semantic.map_or(true,|s|r.semantic==s)).collect()
    }
}
#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn individual_results_and_retry(){
  let mut idx=Index::default();
  for i in 0..100{let status=if i<97{Status::Success}else if i<99{Status::Failed}else{Status::Timeout};
   idx.publish(Record{task:"scan".into(),subject:i.to_string(),attempt:1,status,semantic:Semantic::NoMatch}).unwrap();}
  assert_eq!(idx.select("scan",Status::Success,None).len(),97);
  assert_eq!(idx.select("scan",Status::Failed,None).len(),2);
  assert_eq!(idx.select("scan",Status::Timeout,None).len(),1);
  assert_eq!(idx.select("scan",Status::Success,Some(Semantic::Positive)).len(),0);
  let r=Record{task:"scan".into(),subject:"99".into(),attempt:2,status:Status::Success,semantic:Semantic::Positive};
  idx.publish(r.clone()).unwrap();assert!(idx.publish(r).is_err());
  assert_eq!(idx.select("scan",Status::Success,Some(Semantic::Positive)).len(),1);
 }
}
