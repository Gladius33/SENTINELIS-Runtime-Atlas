use aegis_core::{status,signed_review};
use ed25519_dalek::{SigningKey,Signer};
fn hex(b:&[u8])->String{b.iter().map(|x|format!("{x:02x}")).collect()}
#[test]fn status_is_unverified_and_lock_has_priority(){
 let mut r=status::Request{schema:"aegis.status-import/v1".into(),expected_epoch:"7".into(),line:"AEGIS_STATUS_V1 epoch=7 locked=1 obs_seq=2 context=1 reserved=10 confirmed=10 sample_ms=123 code=0".into()};
 let v=status::parse(&r).unwrap();assert_eq!(v.health,"locked");assert_eq!(v.mode,"imported_target_report_unverified");assert_eq!(v.reserved,10);
 r.expected_epoch="8".into();assert!(status::parse(&r).is_err());r.expected_epoch="7".into();
 r.line=r.line.replace("locked=1","locked=3");assert!(status::parse(&r).is_err());
}
#[test]fn signature_only_does_not_claim_artifact_verification(){
 let k=SigningKey::from_bytes(&[19;32]);let b=br#"{"schema":"aegis.deployment/v1","mode":"lab_candidate_only"}"#;
 let mut r=signed_review::Request{schema:"aegis.signed-review/v1".into(),document_hex:hex(b),signature_hex:hex(&k.sign(b).to_bytes()),trust_hex:hex(&k.verifying_key().to_bytes())};
 assert_eq!(signed_review::verify(&r).unwrap().mode,"signature_only");
 r.document_hex=hex(br#"{"schema":"aegis.deployment/v1","mode":"modified"}"#);assert!(signed_review::verify(&r).is_err());
 r.document_hex=hex(b);r.trust_hex=hex(&SigningKey::from_bytes(&[20;32]).verifying_key().to_bytes());assert!(signed_review::verify(&r).is_err());
}
