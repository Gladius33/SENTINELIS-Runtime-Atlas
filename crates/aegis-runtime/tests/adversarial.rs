use aegis_runtime::*;
fn policy()->Policy{Policy{words:[MAGIC,7,11,12,13,14,15,70,70,100,10,50,20]}}
fn next(s:&mut u64)->u64{*s^=*s<<13;*s^=*s>>7;*s^=*s<<17;*s}
#[test]
fn seeded_adversarial_transactions(){
 let mut count=0u64;
 for seed in 1..=128{
  let mut rng=seed;
  let mut g=State::start(policy()).unwrap();let mut a=State::start(policy()).unwrap();let mut now=1;let mut seq=[0u64,0];let mut obs=0;let mut independent=[0u64;2];
  for _ in 0..512{
   let x=next(&mut rng);now+=x%3;
   match x%8{
    0|1=>{obs+=1;let actor=if x&16==0{13}else{11};let before=g.obs_seq;let r=g.observe(actor,7,obs,(x>>5)&1,now);if actor!=13{assert_eq!(r.code,AUTH);assert_eq!(g.obs_seq,before);}}
    2=>{let before=a.spent;let r=a.apply(11,Reply{epoch:7,token:x,subject:0,amount:10,revision:1,deadline:now+1,..Reply::default()},now);assert_eq!(r.code,AUTH);assert_eq!(a.spent,before);}
    _=>{
     let s=((x>>9)&1) as usize;seq[s]+=1;
     let amount=1+(x>>12)%14;let sequence=if x&128==0{seq[s]}else{seq[s].saturating_sub(1)};
     let epoch=if x&256==0{7}else{8};let locked=g.locked;
     let r=g.reserve(11+s as u64,epoch,sequence,amount,now);
     if r.code==OK{
      assert_eq!(locked,0);assert_eq!(epoch,7);assert!(amount<=10);assert_eq!(g.obs_safe,1);assert!(now-g.obs_at<50);
      let grant=g.dispatch(r.token,now);assert_eq!(grant.code,OK);
      let delay=(x>>20)%24;now+=delay;
      let ack=a.apply(14,grant,now);
      if ack.code==OK{independent[s]+=amount;}
      let actual=if x%31==0{None}else{Some(ack)};
      let settled=g.settle(grant.token,actual);
      if actual.is_none()||ack.code!=OK{assert_eq!(settled.code,UNCERTAIN);assert_eq!(g.locked,1);}
     }
    }
   }
   assert!(g.invariant()&&a.invariant());
   for i in 0..2{assert!(independent[i]<=70);assert_eq!(independent[i],a.spent[i]);assert!(g.spent[i]<=independent[i]);assert!(independent[i]<=g.spent[i]+g.reserved[i]);}
   assert!(independent.iter().sum::<u64>()<=100);count+=1;
  }
 }
 assert_eq!(count,65_536);
}
#[test]
fn boundary_integer_values_do_not_wrap(){
 let mut g=State::start(policy()).unwrap();
 assert_eq!(g.observe(13,7,1,1,u64::MAX-1).code,OK);
 assert_eq!(g.reserve(11,7,1,10,u64::MAX-1).code,STALE);
 assert_eq!(g.reserve(11,7,2,u64::MAX,u64::MAX).code,STALE);
 assert!(g.invariant());
}
#[test]
fn late_delivery_retains_reservation_after_timeout(){
 let mut g=State::start(policy()).unwrap();let mut a=State::start(policy()).unwrap();
 assert_eq!(g.observe(13,7,1,1,100).code,OK);
 let r=g.reserve(11,7,1,10,100);let grant=g.dispatch(r.token,100);
 assert_eq!(g.settle(grant.token,None).code,UNCERTAIN);
 let ack=a.apply(14,grant,101);assert_eq!(ack.code,OK);
 assert_eq!(g.settle(grant.token,Some(ack)).code,LOCKED);
 assert_eq!(g.reserved,[10,0]);assert_eq!(a.spent,[10,0]);assert!(g.invariant());
}
