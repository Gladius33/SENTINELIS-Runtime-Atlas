//! Verify an exported signed document against an independently supplied raw Ed25519 public key.
use ed25519_dalek::{Signature,VerifyingKey};
use serde::{Deserialize,Serialize};
use sha2::{Sha256,Digest};
#[derive(Debug,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request{pub schema:String,pub document_hex:String,pub signature_hex:String,pub trust_hex:String}
fn decode(s:&str,limit:usize)->Result<Vec<u8>,String>{
 if s.len()%2!=0||s.len()>limit*2||!s.bytes().all(|b|b.is_ascii_hexdigit()){return Err("invalid hex".into());}
 (0..s.len()).step_by(2).map(|i|u8::from_str_radix(&s[i..i+2],16).map_err(|_|"hex".into())).collect()
}
#[derive(Debug,Serialize)]
pub struct Report{pub schema:&'static str,pub mode:&'static str,pub document_sha256:String,pub document:serde_json::Value,pub document_text:String,pub warnings:Vec<&'static str>}
pub fn verify(r:&Request)->Result<Report,String>{
 if r.schema!="aegis.signed-review/v1"{return Err("review schema".into());}
 let bytes=decode(&r.document_hex,65536)?;
 let key:[u8;32]=decode(&r.trust_hex,32)?.try_into().map_err(|_|"public key length")?;
 let sig:[u8;64]=decode(&r.signature_hex,64)?.try_into().map_err(|_|"signature length")?;
 VerifyingKey::from_bytes(&key).map_err(|_|"invalid public key")?.verify_strict(&bytes,&Signature::from_bytes(&sig)).map_err(|_|"signature verification failed")?;
 let doc:serde_json::Value=serde_json::from_slice(&bytes).map_err(|_|"signed document is not JSON")?;
 if !matches!(doc.get("schema").and_then(|v|v.as_str()),Some("aegis.deployment/v1"|"aegis.evidence-checkpoint/v1")){return Err("unsupported signed document".into());}
 Ok(Report{schema:"aegis.signed-review-report/v1",mode:"signature_only",document_sha256:format!("{:x}",Sha256::digest(&bytes)),document:doc,document_text:String::from_utf8(bytes).map_err(|_|"invalid UTF-8 signed document")?,warnings:vec!["Signature checked over exact bytes against supplied trust key. Artifacts, local journal and target state are NOT verified by this screen. Use offline CLI for full file verification.","Signature is not proof of kernel enforcement, physical safety or operator truth."]})
}
