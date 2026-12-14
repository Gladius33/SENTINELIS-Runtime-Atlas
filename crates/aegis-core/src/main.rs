use std::{env,fs::File,io::Read,process::ExitCode};
use aegis_core::{model::Snapshot,topology,workflow,language,policy,verify,threat,status,signed_review};
fn read(path:&str)->Result<Snapshot,String>{
 let mut bytes=Vec::new();
 File::open(path).map_err(|e|e.to_string())?.take(8388609).read_to_end(&mut bytes).map_err(|e|e.to_string())?;
 if bytes.len()>8388608{return Err("inventory too large".into());}
 let s:Snapshot=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;s.validate()?;Ok(s)
}
fn small(path:&str)->Result<Vec<u8>,String>{let mut b=Vec::new();File::open(path).map_err(|e|e.to_string())?.take(1048577).read_to_end(&mut b).map_err(|e|e.to_string())?;if b.len()>1048576{return Err("input too large".into());}Ok(b)}
fn run()->Result<(),String>{
 let args:Vec<_>=env::args().skip(1).collect();
 match args.as_slice(){
 [cmd,path] if cmd=="validate-inventory"=>{let s=read(path)?;println!("valid inventory: {} nodes, {} relations, {} sections",s.nodes.len(),s.relations.len(),s.sections.len());}
 [cmd,path] if cmd=="simulate-workflow"=>{let mut bytes=Vec::new();File::open(path).map_err(|e|e.to_string())?.take(1048577).read_to_end(&mut bytes).map_err(|e|e.to_string())?;if bytes.len()>1048576{return Err("workflow too large".into());}let w:workflow::Workflow=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;println!("{}",serde_json::to_string(&workflow::execute(&w)?).map_err(|e|e.to_string())?);}
 [cmd,path] if cmd=="compile-language"=>{let bytes=small(path)?;let source:String=serde_json::from_slice(&bytes).map_err(|e|e.to_string())?;println!("{}",serde_json::to_string(&language::analyze(language::compile(&source)?)?).map_err(|e|e.to_string())?);}
 [cmd,path] if cmd=="compile-source"=>{let bytes=small(path)?;let source=std::str::from_utf8(&bytes).map_err(|e|e.to_string())?;println!("{}",serde_json::to_string(&language::analyze(language::compile(source)?)?).map_err(|e|e.to_string())?);}
 [cmd,path] if cmd=="analyze-workflow"=>{let w:workflow::Workflow=serde_json::from_slice(&small(path)?).map_err(|e|e.to_string())?;println!("{}",serde_json::to_string(&language::analyze(w)?).map_err(|e|e.to_string())?);}
 [cmd,path] if cmd=="compile-policy-source"=>{let bytes=small(path)?;let source=std::str::from_utf8(&bytes).map_err(|e|e.to_string())?;println!("{}",serde_json::to_string(&policy::compile_source(source)?).map_err(|e|e.to_string())?);}
 [cmd,path] if cmd=="compile-policy"=>{let source:String=serde_json::from_slice(&small(path)?).map_err(|e|e.to_string())?;println!("{}",serde_json::to_string(&policy::compile_source(&source)?).map_err(|e|e.to_string())?);}
 [cmd,path] if cmd=="stage-policy"=>{let p:policy::Policy=serde_json::from_slice(&small(path)?).map_err(|e|e.to_string())?;println!("{}",serde_json::to_string(&policy::stage(&p)?).map_err(|e|e.to_string())?);}
 [cmd,path] if cmd=="verify-runtime"=>{let req:verify::Request=serde_json::from_slice(&small(path)?).map_err(|e|e.to_string())?;println!("{}",serde_json::to_string(&verify::explore(&req)?).map_err(|e|e.to_string())?);}
 [cmd] if cmd=="dosing-demo"=>{println!("{}",serde_json::to_string(&verify::dosing_demo()?).map_err(|e|e.to_string())?);}
 [cmd] if cmd=="fault-campaign"=>{let report=verify::campaign();println!("{}",serde_json::to_string(&report).map_err(|e|e.to_string())?);}
 [cmd,path] if cmd=="analyze-threat"=>{let model:threat::Model=serde_json::from_slice(&small(path)?).map_err(|e|e.to_string())?;println!("{}",serde_json::to_string(&threat::analyze(&model)?).map_err(|e|e.to_string())?);}
 [cmd,path] if cmd=="import-status"=>{let req:status::Request=serde_json::from_slice(&small(path)?).map_err(|e|e.to_string())?;println!("{}",serde_json::to_string(&status::parse(&req)?).map_err(|e|e.to_string())?);}
 [cmd,path] if cmd=="verify-signed-review"=>{let req:signed_review::Request=serde_json::from_slice(&small(path)?).map_err(|e|e.to_string())?;println!("{}",serde_json::to_string(&signed_review::verify(&req)?).map_err(|e|e.to_string())?);}
 [cmd,path] if cmd=="topology"=>{println!("{}",serde_json::to_string(&topology::project(&read(path)?)?).map_err(|e|e.to_string())?);}
 [cmd,a,b] if cmd=="diff"=>{println!("{}",serde_json::to_string(&topology::compare(&read(a)?,&read(b)?)?).map_err(|e|e.to_string())?);}
 _=>return Err("usage: aegis-core validate-inventory FILE | topology FILE | diff BEFORE AFTER | simulate-workflow FILE | compile-source FILE | analyze-workflow FILE | stage-policy FILE | compile-policy-source FILE | verify-runtime FILE | fault-campaign | dosing-demo | analyze-threat FILE | import-status FILE | verify-signed-review FILE".into())
 }Ok(())
}
fn main()->ExitCode{match run(){Ok(())=>ExitCode::SUCCESS,Err(e)=>{eprintln!("{e}");ExitCode::FAILURE}}}
