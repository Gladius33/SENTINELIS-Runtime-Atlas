use aegis_core::workflow::{execute,Workflow,Report};
use aegis_core::subject::{Status,Semantic};
use serde_json::{json,Value};

fn parse(v:Value)->Workflow{serde_json::from_value(v).unwrap()}
fn outcome(status:&str,semantic:&str,ms:u64)->Value{json!({"status":status,"semantic":semantic,"duration_ms":ms})}
fn task(id:&str,action:Value)->Value{json!({"id":id,"selector":{"type":"all"},"action":action,"timeout_ms":100})}
fn base(subjects:Vec<Value>,tasks:Vec<Value>,parallelism:usize)->Value{json!({"schema":"aegis.workflow/v1","run_id":"test","parallelism":parallelism,"subjects":subjects,"tasks":tasks})}
fn subject(id:&str)->Value{json!({"id":id,"kind":"robot","attributes":{"integrity":"ok"}})}
fn demo()->Workflow{serde_json::from_str(include_str!("../../../examples/subject-workflow.json")).unwrap()}
fn final_record<'a>(r:&'a Report,t:&str,s:&str)->&'a aegis_core::workflow::Final{r.finals.iter().find(|f|f.task==t&&f.subject==s).unwrap()}

#[test]
fn same_subject_reactive_without_global_barrier_and_retry_history(){
 let r=execute(&demo()).unwrap();
 let a=final_record(&r,"authorize_preview","robot_a").record.as_ref().unwrap();
 let b=final_record(&r,"inspect","robot_b").record.as_ref().unwrap();
 assert!(a.end_ms<b.end_ms);
 assert_eq!(a.start_ms,4);
 assert_eq!(r.peak_parallelism,2);
 assert_eq!(r.attempts.iter().filter(|x|x.task=="inspect"&&x.subject=="robot_c").count(),2);
 assert_eq!(final_record(&r,"inspect","robot_c").record.as_ref().unwrap().status,Status::Timeout);
 assert_eq!(final_record(&r,"authorize_preview","robot_c").disposition,"dependency_unmatched");
 assert_eq!(final_record(&r,"isolate_preview","robot_c").disposition,"executed");
 assert!(r.events.windows(2).all(|p|p[1].sequence==p[0].sequence+1&&p[1].time_ms>=p[0].time_ms));
 let other=execute(&demo()).unwrap();
 assert_eq!(serde_json::to_value(&r).unwrap(),serde_json::to_value(&other).unwrap());
 assert_eq!(r.report_sha256.len(),64);
}
#[test]
fn ninety_seven_two_one_and_semantic_filter(){
 let subjects=(0..100).map(|i|subject(&format!("s{i:03}"))).collect();
 let mut t=task("scan",json!({"type":"simulate","default":outcome("success","positive",1),"overrides":{"s097":[outcome("failed","unknown",1)],"s098":[outcome("failed","unknown",1)],"s099":[outcome("timeout","unknown",2)],"s000":[outcome("success","no_match",1)]}}));
 t["timeout_ms"]=json!(2);
 let mut child=task("follow",json!({"type":"noop","duration_ms":1}));
 child["after"]=json!([{"task":"scan","status":"success","semantic":"positive"}]);
 let r=execute(&parse(base(subjects,vec![t,child],16))).unwrap();
 let scan:Vec<_>=r.attempts.iter().filter(|a|a.task=="scan").collect();
 assert_eq!(scan.iter().filter(|a|a.status==Status::Success).count(),97);
 assert_eq!(scan.iter().filter(|a|a.status==Status::Failed).count(),2);
 assert_eq!(scan.iter().filter(|a|a.status==Status::Timeout).count(),1);
 assert_eq!(r.attempts.iter().filter(|a|a.task=="follow").count(),96);
 assert_eq!(final_record(&r,"scan","s000").record.as_ref().unwrap().semantic,Semantic::NoMatch);
 assert_eq!(final_record(&r,"follow","s000").disposition,"dependency_unmatched");
 assert_eq!(r.finals.len(),200);
}
#[test]
fn missing_is_not_false_and_skips_are_not_attempts(){
 let subjects=vec![subject("a"),json!({"id":"b","kind":"robot"}),json!({"id":"c","kind":"robot","attributes":{"integrity":"bad"}})];
 let mut t=task("guard",json!({"type":"noop","duration_ms":0}));
 t["condition"]=json!({"attribute":"integrity","equals":"ok"});
 let r=execute(&parse(base(subjects,vec![t],2))).unwrap();
 assert_eq!(final_record(&r,"guard","b").disposition,"condition_unknown");
 assert_eq!(final_record(&r,"guard","c").disposition,"condition_false");
 assert_eq!(r.attempts.len(),1);assert_eq!(r.virtual_elapsed_ms,0);
}
#[test]
fn deadline_and_retry_exhaustion_and_no_intermediate_trigger(){
 let mut t=task("scan",json!({"type":"simulate","default":outcome("success","positive",10),"overrides":{"a":[outcome("success","positive",11),outcome("success","positive",10)]}}));
 t["timeout_ms"]=json!(10);t["retries"]=json!(1);
 let mut child=task("failure",json!({"type":"noop","duration_ms":1}));
 child["after"]=json!([{"task":"scan","status":"timeout"}]);
 let r=execute(&parse(base(vec![subject("a")],vec![t,child],1))).unwrap();
 assert_eq!(r.attempts[0].status,Status::Timeout);
 assert_eq!(r.attempts[0].semantic,Semantic::Unknown);
 assert_eq!(r.attempts[1].status,Status::Success);
 assert_eq!(r.attempts[1].end_ms,20);
 assert_eq!(final_record(&r,"failure","a").disposition,"dependency_unmatched");
}
#[test]
fn selectors_and_join_never_cross_subjects(){
 let mut left=task("left",json!({"type":"noop","duration_ms":1}));left["selector"]=json!({"type":"ids","ids":["a"]});
 let mut right=task("right",json!({"type":"noop","duration_ms":1}));right["selector"]=json!({"type":"ids","ids":["b"]});
 let mut join=task("join",json!({"type":"noop","duration_ms":1}));join["after"]=json!([{"task":"left","status":"success"},{"task":"right","status":"success"}]);
 let r=execute(&parse(base(vec![subject("a"),subject("b")],vec![left,right,join],2))).unwrap();
 assert_eq!(r.attempts.len(),2);assert!(r.finals.iter().filter(|f|f.task=="join").all(|f|f.disposition=="dependency_unmatched"));
}
#[test]
fn rejects_cycles_unknown_dependencies_duplicate_ids_and_invalid_outcomes(){
 let mut a=task("a",json!({"type":"noop","duration_ms":1}));a["after"]=json!([{"task":"b","status":"success"}]);
 let mut b=task("b",json!({"type":"noop","duration_ms":1}));b["after"]=json!([{"task":"a","status":"success"}]);
 assert!(execute(&parse(base(vec![subject("x")],vec![a.clone(),b],1))).unwrap_err().contains("cycle"));
 assert!(execute(&parse(base(vec![subject("x")],vec![a],1))).is_err());
 let t=task("a",json!({"type":"noop","duration_ms":1}));
 assert!(execute(&parse(base(vec![subject("x"),subject("x")],vec![t.clone()],1))).is_err());
 assert!(execute(&parse(base(vec![subject("x")],vec![t.clone()],17))).is_err());
 let mut invalid=t.clone();invalid["action"]=json!({"type":"simulate","default":outcome("failed","positive",1)});
 assert!(execute(&parse(base(vec![subject("x")],vec![invalid],1))).is_err());
 let mut unknown=t;unknown["action"]["command"]=json!("not allowed");
 assert!(serde_json::from_value::<Workflow>(base(vec![subject("x")],vec![unknown],1)).is_err());
}
#[test]
fn workflow_digest_binds_attempts_and_source_reference(){
 let w=demo();let a=execute(&w).unwrap();
 let mut changed=w.clone();changed.source_snapshot_sha256=Some("a".repeat(64));
 let b=execute(&changed).unwrap();
 assert_ne!(a.workflow_sha256,b.workflow_sha256);assert_ne!(a.attempts[0].evidence_sha256,b.attempts[0].evidence_sha256);
 changed.source_snapshot_sha256=Some("not-a-hash".into());assert!(execute(&changed).is_err());
}
