use aegis_core::{language,policy,workflow::{Workflow,execute}};
use serde_json::{json,Value};
fn demo()->Workflow{serde_json::from_str(include_str!("../../../examples/subject-workflow.json")).unwrap()}
#[test]fn language_roundtrip_preserves_every_ir_field_and_report(){
 let mut w=demo();w.subjects[0].attributes.insert("quote".into(),"a \"quoted\" value\n\\ # é".into());
 w.source_snapshot_sha256=Some("a".repeat(64));
 let source=language::format(&w).unwrap();
 let compiled=language::compile(&source).unwrap();
 assert_eq!(serde_json::to_value(&w).unwrap(),serde_json::to_value(&compiled).unwrap());
 assert_eq!(execute(&w).unwrap().report_sha256,execute(&compiled).unwrap().report_sha256);
 assert_eq!(source,language::format(&compiled).unwrap());
}
#[test]fn strict_syntax_and_semantics(){
 let s=include_str!("../../../examples/industrial.aegis");
 assert!(language::compile(s).is_ok());
 for bad in [s.replace("action inspect check integrity \"ok\" 2",""),s.replace("timeout 10","timeout 0"),s.replace("select all","select ids absent"),format!("{s}\nafter inspect followup_preview success any\n"),format!("{s}\nexec shell\n"),format!("{s}\naction inspect noop 1\n"),format!("{s}\nattribute robot_a integrity duplicate\n"),format!("{s}\nattribute robot_a k \"broken\n")]{
  assert!(language::compile(&bad).is_err(),"{bad}");
 }
 assert!(language::compile(&"x".repeat(262145)).is_err());
}
#[test]fn analysis_reports_empty_and_partial_selectors(){
 let mut w=demo();w.tasks[0].selector=aegis_core::workflow::Selector::Kind{kind:"absent".into()};
 let a=language::analyze(w).unwrap();
 assert!(a.warnings.iter().any(|w|w.contains("no subjects")));
 assert!(a.warnings.iter().any(|w|w.contains("does not select every")));
}
fn policy_demo()->Value{serde_json::from_str(include_str!("../../../examples/channel-policy.json")).unwrap()}
fn stage(v:Value)->Result<policy::Staging,String>{policy::stage(&serde_json::from_value(v).unwrap())}
#[test]fn mediated_allow_and_direct_forbid_are_compatible(){
 let s=stage(policy_demo()).unwrap();
 assert_eq!(s.mode,"review_only");assert_eq!(s.explicit_edges,2);
 assert!(s.fragment.contains("allow aegis_controller_t aegis_guard_t:channel connect;"));
 assert!(!s.fragment.contains("allow aegis_controller_t aegis_actuator_t:channel connect;"));
 assert_eq!(s.fragment_sha256.len(),64);
}
#[test]fn rejects_conflicts_reachability_and_injection(){
 let mut p=policy_demo();p["allow"].as_array_mut().unwrap().push(json!({"from":"controller","to":"actuator"}));assert!(stage(p).unwrap_err().contains("conflicts"));
 let mut p=policy_demo();p["no_path"]=json!([{"from":"controller","to":"actuator"}]);assert!(stage(p).unwrap_err().contains("controller -> guard -> actuator"));
 let mut p=policy_demo();p["types"][0]["security_type"]=json!("aegis_x; allow default");assert!(stage(p).is_err());
 let mut p=policy_demo();p["types"][0]["security_type"]=json!("default");assert!(stage(p).is_err());
 let mut p=policy_demo();p["allow"][0]["from"]=json!("absent");assert!(stage(p).is_err());
}

#[test]fn no_path_detects_cycles_including_self_reachability(){
 let mut p=policy_demo();
 p["allow"].as_array_mut().unwrap().push(json!({"from":"actuator","to":"controller"}));
 p["no_path"]=json!([{"from":"controller","to":"controller"}]);
 assert!(stage(p).unwrap_err().contains("controller -> guard -> actuator -> controller"));
}

#[test]fn policy_language_round_trip_and_intent_hash_includes_constraints(){
 let original=stage(policy_demo()).unwrap();
 let compiled=policy::compile_source(&original.source).unwrap();
 assert_eq!(original.source,compiled.source);
 assert_eq!(original.intent_sha256,compiled.intent_sha256);
 assert_eq!(original.fragment_sha256,compiled.fragment_sha256);
 let mut reordered=policy_demo();
 reordered["types"].as_array_mut().unwrap().reverse();
 reordered["allow"].as_array_mut().unwrap().reverse();
 let canonical=stage(reordered).unwrap();
 assert_eq!(canonical.intent_sha256,original.intent_sha256);
 assert_eq!(canonical.fragment_sha256,original.fragment_sha256);
 let mut changed=policy_demo();changed["forbid"]=json!([]);
 let other=stage(changed).unwrap();
 assert_eq!(other.fragment_sha256,original.fragment_sha256);
 assert_ne!(other.intent_sha256,original.intent_sha256);
 let mut changed=policy_demo();changed["no_path"]=json!([{"from":"actuator","to":"controller"}]);
 let other=stage(changed).unwrap();
 assert_eq!(other.fragment_sha256,original.fragment_sha256);
 assert_ne!(other.intent_sha256,original.intent_sha256);
}
#[test]fn policy_source_rejects_bad_syntax_and_conflicting_intent(){
 let s=include_str!("../../../examples/channel-policy.aegis");
 assert!(policy::compile_source(s).is_ok());
 for bad in [s.replace("channel-policy v1","channel-policy v2"),format!("{s}\nallow controller actuator\n"),format!("{s}\nno_path controller actuator\n"),format!("{s}\nallow controller absent\n"),format!("{s}\nallow controller guard\n"),format!("{s}\nallow controller guard extra\n"),format!("{s}\nexec shell\n"),format!("{s}\nbind bad aegis_x;allow\n")]{assert!(policy::compile_source(&bad).is_err(),"{bad}");}
}
