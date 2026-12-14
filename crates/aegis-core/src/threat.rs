//! Declared dependency impact and STRIDE review prompts. No automatic enforcement.
use serde::{Deserialize,Serialize};
use std::collections::{BTreeMap,BTreeSet,VecDeque};
#[derive(Clone,Copy,Debug,PartialEq,Eq,Serialize,Deserialize)]
#[serde(rename_all="snake_case")]
pub enum Health{Healthy,Unknown,Unavailable,Compromised}
#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,Serialize)]
#[serde(rename_all="snake_case")]
pub enum Impact{Normal,Review,Degraded,Hold}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asset{pub id:String,pub role:String,pub zone:String,pub criticality:String,pub health:Health}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dependency{pub dependent:String,pub prerequisite:String,pub required:bool}
#[derive(Clone,Debug,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Model{pub schema:String,pub sector:String,pub assets:Vec<Asset>,pub dependencies:Vec<Dependency>}
#[derive(Debug,Serialize)]
pub struct ResultRow{pub id:String,pub health:Health,pub impact:Impact,pub causes:Vec<String>}
#[derive(Debug,Serialize)]
pub struct Finding{pub asset:String,pub category:&'static str,pub scenario:&'static str,pub control:&'static str,pub status:&'static str}
#[derive(Debug,Serialize)]
pub struct Report{pub schema:&'static str,pub sector:String,pub assets:Vec<ResultRow>,pub findings:Vec<Finding>,pub boundaries:Vec<Dependency>,pub warnings:Vec<&'static str>}
fn id(s:&str)->bool{!s.is_empty()&&s.len()<=128&&s.bytes().all(|b|b.is_ascii_alphanumeric()||b"_.:-".contains(&b))}
pub fn analyze(m:&Model)->Result<Report,String>{
 if m.schema!="aegis.threat/v1"||!matches!(m.sector.as_str(),"industrial"|"robotics"|"medical"|"mobility"|"general")||m.assets.is_empty()||m.assets.len()>256||m.dependencies.len()>2048{return Err("threat model bounds".into());}
 let mut assets=BTreeMap::new();
 for a in &m.assets{
  if !id(&a.id)||!id(&a.role)||!id(&a.zone)||!matches!(a.criticality.as_str(),"unknown"|"low"|"medium"|"high"|"critical")||assets.insert(a.id.clone(),a).is_some(){return Err("invalid or duplicate asset".into());}
 }
 let mut edges=BTreeSet::new();let mut reverse:BTreeMap<&str,Vec<&Dependency>>=BTreeMap::new();let mut boundaries=vec![];
 for d in &m.dependencies{
  if d.dependent==d.prerequisite||!assets.contains_key(&d.dependent)||!assets.contains_key(&d.prerequisite)||!edges.insert((&d.dependent,&d.prerequisite)){return Err("invalid or duplicate dependency".into());}
  reverse.entry(&d.prerequisite).or_default().push(d);
  if assets[&d.dependent].zone!=assets[&d.prerequisite].zone{boundaries.push(d.clone());}
 }
 let mut impacts:BTreeMap<String,Impact>=BTreeMap::new();let mut causes:BTreeMap<String,BTreeSet<String>>=BTreeMap::new();
 for (id,a) in &assets{impacts.insert(id.clone(),if a.health==Health::Healthy{Impact::Normal}else if a.health==Health::Unknown{Impact::Review}else{Impact::Hold});causes.insert(id.clone(),BTreeSet::new());}
 // Propagate each explicit fault independently; a non-required edge stops further propagation.
 for (origin,a) in &assets{
  if a.health==Health::Healthy{continue;}
  causes.get_mut(origin).unwrap().insert(origin.clone());
  let mut q=VecDeque::from([origin.as_str()]);let mut seen=BTreeSet::from([origin.as_str()]);
  while let Some(current)=q.pop_front(){
   for d in reverse.get(current).into_iter().flatten(){
    let next=d.dependent.as_str();
    let impact=if !d.required{Impact::Review}else if a.health==Health::Unknown||matches!(assets[next].criticality.as_str(),"high"|"critical"|"unknown"){Impact::Hold}else{Impact::Degraded};
    let previous=impacts.get_mut(next).unwrap();*previous=(*previous).max(impact);
    causes.get_mut(next).unwrap().insert(origin.clone());
    if d.required&&seen.insert(next){q.push_back(next);}
   }
  }
 }
 let mut findings=vec![];
 let mut add=|a:&Asset,category,scenario,control|findings.push(Finding{asset:a.id.clone(),category,scenario,control,status:"review_required"});
 for a in assets.values(){
  add(a,"spoofing","Untrusted actor claims a trusted identity","Verify kernel security type and lifecycle binding");
  add(a,"tampering","Configuration or state is altered","Verify approved signed configuration and protected trust anchors");
  add(a,"repudiation","Action outcome cannot be attributed","Correlate request, decision, effect and loss-aware evidence");
  add(a,"information_disclosure","Metadata or payload crosses a trust boundary","Minimize collection and review access and retention");
  add(a,"denial_of_service","Queue, clock or dependency unavailable","Bound resources and test safe degraded behavior");
  add(a,"elevation_of_privilege","Actor gains broader type or ability","Review full installed policy and negative access tests");
  if matches!(a.role.as_str(),"actuator"|"controller"|"shared_resource"){add(a,"cyberphysical","Individually valid commands violate cumulative limits","Reserve subject and shared budgets; reconcile uncertain effects");}
  if a.role=="sensor"{add(a,"cyberphysical","Stale or misleading observation permits action","Verify freshness and independent measurement provenance");}
  match m.sector.as_str(){
   "industrial" if matches!(a.role.as_str(),"controller"|"actuator"|"shared_resource")=>add(a,"industrial_process","Recipe or batch limit is exceeded across valid commands","Review process invariants, aggregate limits and controlled reconciliation"),
   "robotics" if matches!(a.role.as_str(),"controller"|"actuator")=>add(a,"robotics_motion","Shared workspace or motion constraint is violated","Review collision envelope, shared resources and independent stop mechanism"),
   "medical"=>add(a,"medical_review","Loss of alarm, measurement integrity or confidentiality","Review alarm availability, clinical hazards and data minimization with qualified experts"),
   "mobility"=>add(a,"mobility_review","Stale control data or cross-domain fault propagates","Review freshness, domain isolation, timing and safe transition requirements"),
   _=>{}
  }
 }
 let rows=assets.into_iter().map(|(id,a)|ResultRow{health:a.health,impact:impacts[&id],causes:causes.remove(&id).unwrap().into_iter().collect(),id}).collect();
 Ok(Report{schema:"aegis.threat-report/v1",sector:m.sector.clone(),assets:rows,findings,boundaries,warnings:vec!["Declared scenario only; risk prompts are not discovered vulnerabilities, probabilities or compliance findings.","Dependency direction: dependent requires prerequisite. Unknown required input leads to hold; optional path stops propagation. Criticality is operator-declared.","Hold/degraded are recommendations, not automatically safe actions or runtime commands. Shared hazards and physical recovery require independent engineering review."]})
}
