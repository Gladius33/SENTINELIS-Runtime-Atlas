use aegis_runtime::*;
fn policy()->Policy{Policy{words:[MAGIC,7,11,12,13,14,15,70,70,100,10,50,20]}}
fn state()->State{State::start(policy()).unwrap()}
fn ready()->State{let mut s=state();assert_eq!(s.observe(13,7,1,1,100).code,OK);s}
#[test]fn signature_and_policy(){
 use ed25519_dalek::{Signer,SigningKey};
 let p=policy();let mut b=[0;104];for(i,w)in p.words.iter().enumerate(){b[i*8..i*8+8].copy_from_slice(&w.to_le_bytes());}
 let key=SigningKey::from_bytes(&[42;32]); // deterministic test-only seed
 let sig=key.sign(&b).to_bytes();let pubkey=key.verifying_key().to_bytes();
 assert_eq!(Policy::verify(&b,&pubkey,&sig),Some(p));
 b[8]^=1;assert!(Policy::verify(&b,&pubkey,&sig).is_none());
 let mut p=policy();p.words[3]=p.words[2];assert!(State::start(p).is_none());
}
#[test]fn context_identity_and_replay(){
 let mut s=state();assert_eq!(s.reserve(11,7,1,10,0).code,STALE);
 assert_eq!(s.observe(11,7,1,1,1).code,AUTH);
 assert_eq!(s.observe(13,7,1,1,1).code,OK);
 assert_eq!(s.reserve(99,7,2,10,2).code,AUTH);
 assert_eq!(s.reserve(11,8,2,10,2).code,EPOCH);
 assert_eq!(s.reserve(11,7,1,10,2).code,REPLAY);
 assert_eq!(s.reserve(11,7,2,10,51).code,STALE);
 assert_eq!(s.observe(13,7,2,0,52).code,OK);
 assert_eq!(s.reserve(12,7,1,10,52).code,UNSAFE);
}
#[test]fn concurrent_reservations_cannot_oversubscribe(){
 let mut s=ready();let mut a=state();let mut seq=[0,0];
 for i in 0..12{let j=i%2;seq[j]+=1;let r=s.reserve(11+j as u64,7,seq[j],10,100);
  if i<10{assert_eq!(r.code,OK);let g=s.dispatch(r.token,100);let ack=a.apply(14,g,101);assert_eq!(ack.code,OK);assert_eq!(s.settle(g.token,Some(ack)).code,OK);}
  else{assert_eq!(r.code,BUDGET);}
  assert!(s.invariant()&&a.invariant());
 }
 assert_eq!(s.spent,[50,50]);assert_eq!(a.spent,[50,50]);
}
#[test]fn pending_counts_and_release_on_revision(){
 let mut s=ready();for i in 1..=7{assert_eq!(s.reserve(11,7,i,10,101).code,OK);}
 assert_eq!(s.reserve(11,7,8,10,101).code,BUDGET);
 assert_eq!(s.reserved,[70,0]);assert_eq!(s.reserve(12,7,1,10,101).code,OK);
 assert_eq!(s.reserve(12,7,2,10,101).code,CAPACITY);
 assert_eq!(s.observe(13,7,2,1,102).code,OK);
 assert_eq!(s.reserved,[0,0]);assert_eq!(s.dispatch(1,102).code,EXPIRED);assert!(s.invariant());
}
#[test]fn dispatched_uncertainty_never_refunds(){
 let mut s=ready();let r=s.reserve(11,7,1,10,101);let g=s.dispatch(r.token,102);
 assert_eq!(g.code,OK);assert_eq!(s.settle(r.token,None).code,UNCERTAIN);
 assert_eq!(s.reserved,[10,0]);assert_eq!(s.reserve(12,7,1,10,103).code,LOCKED);assert!(s.invariant());
}
#[test]fn actuator_checks_actor_deadline_and_token(){
 let mut s=ready();let mut a=state();let r=s.reserve(11,7,1,10,101);let g=s.dispatch(r.token,101);
 assert_eq!(a.apply(11,g,102).code,AUTH);
 let ack=a.apply(14,g,102);assert_eq!(ack.code,OK);assert_eq!(s.settle(g.token,Some(ack)).code,OK);
 assert_eq!(a.apply(14,g,103).code,REPLAY);
 let r=s.reserve(12,7,1,10,104);let g=s.dispatch(r.token,104);
 assert_eq!(a.apply(14,g,g.deadline).code,EXPIRED);
}
#[test]fn mismatched_ack_locks_and_clock_regression_locks(){
 let mut s=ready();let r=s.reserve(11,7,1,10,101);let mut g=s.dispatch(r.token,101);g.amount=9;
 assert_eq!(s.settle(r.token,Some(g)).code,UNCERTAIN);assert_eq!(s.reserved,[10,0]);
 let mut s=ready();assert_eq!(s.reserve(11,7,1,10,99).code,LOCKED);
}

#[test]fn one_dispatched_at_a_time_and_total_ack_mismatch(){
 let mut s=ready();let mut a=state();
 let first=s.reserve(11,7,1,10,101);let second=s.reserve(12,7,1,10,101);
 assert_eq!(s.dispatch(second.token,101).code,CAPACITY);
 let first=s.dispatch(first.token,101);assert_eq!(first.code,OK);
 assert_eq!(s.dispatch(second.token,101).code,CAPACITY);
 let ack=a.apply(14,first,102);assert_eq!(s.settle(first.token,Some(ack)).code,OK);
 let second=s.dispatch(second.token,102);assert_eq!(second.code,OK);
 let mut ack=a.apply(14,second,103);ack.total=10;
 assert_eq!(s.settle(second.token,Some(ack)).code,UNCERTAIN);
 assert_eq!(s.spent,[10,0]);assert_eq!(s.reserved,[0,10]);assert_eq!(a.spent,[10,10]);assert!(s.invariant());
 assert_eq!(s.settle(second.token,Some(ack)).code,LOCKED);
}
