//! Host-side status parsing. Reported state is not independent physical evidence.
use serde::{Deserialize,Serialize};
#[derive(Debug,Deserialize,Serialize)]
#[serde(deny_unknown_fields)]
pub struct Request{pub schema:String,pub line:String,pub expected_epoch:String}
#[derive(Debug,Serialize)]
pub struct Report{pub schema:&'static str,pub mode:&'static str,pub epoch:String,pub health:&'static str,pub locked:bool,pub observed_sequence:String,pub context:&'static str,pub reserved:u64,pub confirmed:u64,pub sample_ms:String,pub warnings:Vec<&'static str>}
pub fn parse(req:&Request)->Result<Report,String>{
 if req.schema!="aegis.status-import/v1"||req.line.len()>512{return Err("status input bounds".into());}
 let fields:Vec<_>=req.line.trim().split_ascii_whitespace().collect();
 if fields.len()!=9||fields[0]!="AEGIS_STATUS_V1"{return Err("invalid status framing".into());}
 let keys=["epoch","locked","obs_seq","context","reserved","confirmed","sample_ms","code"];
 let mut v=[0u64;8];
 for(i,k)in keys.iter().enumerate(){let (name,value)=fields[i+1].split_once('=').ok_or("invalid status field")?;if name!=*k||value.is_empty()||!value.bytes().all(|b|b.is_ascii_digit()){return Err("invalid status field".into());}v[i]=value.parse().map_err(|_|"invalid status integer")?;}
 let expected=req.expected_epoch.parse::<u64>().map_err(|_|"invalid expected epoch")?;
 if v[7]!=0||v[0]==0||v[0]!=expected||v[1]>1||v[3]>3||v[4]>1_000_000_000||v[5]>1_000_000_000||v[4]+v[5]>1_000_000_000||(v[2]==0&&v[3]!=0)||(v[2]!=0&&v[3]==0){return Err("status denied, inconsistent or wrong epoch".into());}
 let context=["missing","fresh_reported_safe","unsafe_reported","stale"][v[3] as usize];
 Ok(Report{schema:"aegis.runtime-status/v1",mode:"imported_target_report_unverified",epoch:v[0].to_string(),health:if v[1]==1{"locked"}else if v[3]==1{"reported_ready"}else{"not_ready"},locked:v[1]==1,observed_sequence:v[2].to_string(),context,reserved:v[4],confirmed:v[5],sample_ms:v[6].to_string(),warnings:vec!["Read-only reported status; no live connectivity, freshness at import, authenticated provenance or physical effect proof.","No automatic recovery or authorization. A locked epoch requires external reconciliation."]})
}
