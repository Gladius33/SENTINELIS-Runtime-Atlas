use aegis_core::{verify::{self,Mode,Request,Step},threat::{self,Health,Impact}};
fn req(mode:Mode,depth:u8,max_states:usize)->Request{Request{schema:"aegis.verify/v1".into(),mode,depth,max_states}}
#[test]fn protected_prefix_and_deterministic_counts(){
 let r=verify::explore(&req(Mode::Protected,5,50_000)).unwrap();
 assert_eq!(r.verdict,"bounded_pass");assert!(r.states>100&&r.transitions>r.states);assert_eq!(r.deepest_discovered,5);assert!(r.counterexample.is_empty());assert_eq!(r.max_effect_total,3);assert_eq!(r.max_reserved_total,3);
 let second=verify::explore(&req(Mode::Protected,5,50_000)).unwrap();
 assert_eq!(serde_json::to_value(r).unwrap(),serde_json::to_value(second).unwrap());
}
#[test]fn baseline_has_shortest_budget_counterexample(){
 let r=verify::explore(&req(Mode::UnmediatedBaseline,5,50_000)).unwrap();
 assert_eq!(r.verdict,"counterexample");assert_eq!(r.violated,Some("effect_budget"));assert_eq!(r.counterexample.len(),3);
 assert!(r.counterexample.iter().all(|s|matches!(s.step,Step::DirectA|Step::DirectB)));
 assert!(r.counterexample.last().unwrap().effects.iter().any(|&v|v>2));
}
#[test]fn cap_never_claims_pass(){
 let r=verify::explore(&req(Mode::Protected,5,1)).unwrap();assert_eq!(r.verdict,"inconclusive_state_limit");
 assert!(verify::explore(&req(Mode::Protected,0,50_000)).is_err());
 assert!(verify::explore(&req(Mode::Protected,9,50_000)).is_err());
 assert!(verify::explore(&req(Mode::Protected,1,50_001)).is_err());
}
#[test]fn fixed_fault_campaign_all_passes(){
 let r=verify::campaign();for c in &r.cases{assert!(c.passed,"{}: {} / {}",c.id,c.expected,c.observed);}
 assert_eq!(r.total,17);assert_eq!(r.passed,r.total);
}
#[test]fn cumulative_demo(){
 let r=verify::dosing_demo().unwrap();assert_eq!(r.accepted,10);assert_eq!(r.denied,2);assert_eq!(r.protected_total,100);assert_eq!(r.baseline_total,120);
 assert!(r.rows.iter().all(|r|r.protected_total<=100));
}
fn model()->threat::Model{serde_json::from_str(include_str!("../../../examples/threat-industrial.json")).unwrap()}
#[test]fn dependency_impact_stays_scoped_and_optional_stops(){
 let r=threat::analyze(&model()).unwrap();
 let get=|id:&str|r.assets.iter().find(|a|a.id==id).unwrap();
 assert_eq!(get("sensor_a").impact,Impact::Hold);
 assert_eq!(get("controller_a").impact,Impact::Hold);
 assert_eq!(get("actuator_a").impact,Impact::Hold);
 assert_eq!(get("controller_b").impact,Impact::Normal);
 assert_eq!(get("audit").impact,Impact::Review);
 assert_eq!(get("actuator_a").causes,vec!["sensor_a"]);
 assert_eq!(r.boundaries.len(),3);
 assert!(r.findings.iter().all(|f|f.status=="review_required"));
}
#[test]fn cycle_and_unknown_and_invalid_graph(){
 let mut m=model();m.assets[0].health=Health::Unknown;
 m.dependencies.push(threat::Dependency{dependent:"sensor_a".into(),prerequisite:"actuator_a".into(),required:true});
 let r=threat::analyze(&m).unwrap();assert_eq!(r.assets.iter().find(|a|a.id=="actuator_a").unwrap().impact,Impact::Hold);
 m.dependencies.push(threat::Dependency{dependent:"not_present".into(),prerequisite:"sensor_a".into(),required:true});
 assert!(threat::analyze(&m).is_err());
}

#[test]fn sector_prompts_are_review_only(){
 let mut m=model();m.sector="medical".into();
 let r=threat::analyze(&m).unwrap();
 assert!(r.findings.iter().any(|f|f.category=="medical_review"));
 assert!(r.findings.iter().all(|f|f.status=="review_required"));
}
