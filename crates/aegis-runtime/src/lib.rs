#![no_std]
#![forbid(unsafe_code)]
//! Bounded authorization and simulated actuation. No allocation, I/O or clock reads.
use ed25519_dalek::{Signature,VerifyingKey};

pub const MAGIC:u64=0x4145474953363031;
pub const POLICY_BYTES:usize=104;
pub const OK:u64=0;
pub const AUTH:u64=1;
pub const EPOCH:u64=2;
pub const REPLAY:u64=3;
pub const STALE:u64=4;
pub const UNSAFE:u64=5;
pub const BUDGET:u64=6;
pub const INVALID:u64=7;
pub const LOCKED:u64=8;
pub const CAPACITY:u64=9;
pub const EXPIRED:u64=10;
pub const UNCERTAIN:u64=11;
pub const RESERVED:u64=1;
pub const DISPATCHED:u64=2;

#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub struct Policy{pub words:[u64;13]}
impl Policy{
 pub fn decode(bytes:&[u8;POLICY_BYTES])->Option<Self>{
  let mut words=[0;13];
  for (i,c) in bytes.chunks_exact(8).enumerate(){words[i]=u64::from_le_bytes(c.try_into().ok()?);}
  let p=Self{words};if p.valid(){Some(p)}else{None}
 }
 pub fn verify(bytes:&[u8;POLICY_BYTES],public:&[u8;32],signature:&[u8;64])->Option<Self>{
  let key=VerifyingKey::from_bytes(public).ok()?;
  key.verify_strict(bytes,&Signature::from_bytes(signature)).ok()?;
  Self::decode(bytes)
 }
 pub fn valid(&self)->bool{
  let w=&self.words;
  if w[0]!=MAGIC||w[1]==0||w[1]==u64::MAX{return false;}
  for i in 2..7{if w[i]==0||w[i]>u32::MAX as u64||w[2..i].contains(&w[i]){return false;}}
  w[7]>0&&w[8]>0&&w[9]>0&&w[9]<=1_000_000_000&&w[7]<=w[9]&&w[8]<=w[9]&&w[10]>0&&w[10]<=w[7].min(w[8])&&w[11]>0&&w[11]<=60_000&&w[12]>0&&w[12]<=w[11]
 }
 pub fn epoch(&self)->u64{self.words[1]}
 fn actor(&self,actor:u64)->Option<usize>{if actor==self.words[2]{Some(0)}else if actor==self.words[3]{Some(1)}else{None}}
}
#[repr(C)]
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Hash)]
pub struct Grant{pub token:u64,pub subject:u64,pub amount:u64,pub revision:u64,pub deadline:u64,pub phase:u64}
#[repr(C)]
#[derive(Clone,Copy,Debug,Default,PartialEq,Eq,Hash)]
pub struct Reply{pub code:u64,pub epoch:u64,pub token:u64,pub subject:u64,pub amount:u64,pub revision:u64,pub deadline:u64,pub total:u64}
#[repr(C)]
#[derive(Clone,Copy,Debug,PartialEq,Eq,Hash)]
pub struct State{
 pub policy:Policy,pub last_now:u64,pub obs_seq:u64,pub obs_at:u64,pub obs_safe:u64,pub locked:u64,
 pub spent:[u64;2],pub reserved:[u64;2],pub last_seq:[u64;2],pub next_token:u64,pub last_applied:u64,pub pending:[Grant;8]
}
impl State{
 pub const fn empty()->Self{Self{policy:Policy{words:[0;13]},last_now:0,obs_seq:0,obs_at:0,obs_safe:0,locked:1,spent:[0;2],reserved:[0;2],last_seq:[0;2],next_token:0,last_applied:0,pending:[Grant{token:0,subject:0,amount:0,revision:0,deadline:0,phase:0};8]}}
 pub fn start(p:Policy)->Option<Self>{if !p.valid(){return None;}let mut s=Self::empty();s.policy=p;s.locked=0;Some(s)}
 fn response(&self,code:u64)->Reply{Reply{code,epoch:self.policy.epoch(),total:self.spent[0]+self.spent[1],..Reply::default()}}
 fn grant_reply(&self,g:Grant)->Reply{Reply{code:OK,epoch:self.policy.epoch(),token:g.token,subject:g.subject,amount:g.amount,revision:g.revision,deadline:g.deadline,total:self.spent[0]+self.spent[1]}}
 fn check(&mut self,epoch:u64,now:u64)->Result<(),u64>{
  if self.locked!=0{return Err(LOCKED);}
  if epoch!=self.policy.epoch(){return Err(EPOCH);}
  if now<self.last_now{self.locked=1;return Err(LOCKED);}
  self.last_now=now;Ok(())
 }
 pub fn lock(&mut self){self.locked=1;}
 fn release(&mut self,i:usize){let g=self.pending[i];self.reserved[g.subject as usize]-=g.amount;self.pending[i]=Grant::default();}
 fn reap(&mut self,now:u64){
  for i in 0..self.pending.len(){let g=self.pending[i];if g.phase==RESERVED&&(now>=g.deadline||g.revision!=self.obs_seq||self.obs_safe!=1){self.release(i);}}
 }
 fn context(&self,now:u64)->Result<u64,u64>{
  if self.obs_seq==0{return Err(STALE);}
  if self.obs_safe!=1{return Err(UNSAFE);}
  let horizon=self.obs_at.checked_add(self.policy.words[11]).ok_or(STALE)?;
  if now>=horizon{return Err(STALE);}
  Ok(horizon)
 }
 pub fn observe(&mut self,actor:u64,epoch:u64,seq:u64,safe:u64,now:u64)->Reply{
  if actor!=self.policy.words[4]{return self.response(AUTH);}
  if let Err(c)=self.check(epoch,now){return self.response(c);}
  if safe>1||seq==0{return self.response(INVALID);}
  if seq<=self.obs_seq{return self.response(REPLAY);}
  self.obs_seq=seq;self.obs_at=now;self.obs_safe=safe;
  // Only reservations not yet dispatched can be released automatically.
  self.reap(now);self.response(OK)
 }
 pub fn reserve(&mut self,actor:u64,epoch:u64,seq:u64,amount:u64,now:u64)->Reply{
  let Some(subject)=self.policy.actor(actor)else{return self.response(AUTH);};
  if let Err(c)=self.check(epoch,now){return self.response(c);}
  if seq==0||seq<=self.last_seq[subject]{return self.response(REPLAY);}
  self.last_seq[subject]=seq;
  self.reap(now);
  let horizon=match self.context(now){Ok(v)=>v,Err(c)=>return self.response(c)};
  if amount==0||amount>self.policy.words[10]{return self.response(INVALID);}
  let local=self.spent[subject]+self.reserved[subject];
  let total=self.spent[0]+self.spent[1]+self.reserved[0]+self.reserved[1];
  if amount>self.policy.words[7+subject]-local||amount>self.policy.words[9]-total{return self.response(BUDGET);}
  let Some(i)=self.pending.iter().position(|g|g.phase==0)else{return self.response(CAPACITY);};
  let Some(token)=self.next_token.checked_add(1)else{self.lock();return self.response(LOCKED);};
  let Some(expiry)=now.checked_add(self.policy.words[12])else{self.lock();return self.response(LOCKED);};
  let g=Grant{token,subject:subject as u64,amount,revision:self.obs_seq,deadline:horizon.min(expiry),phase:RESERVED};
  self.next_token=token;self.reserved[subject]+=amount;self.pending[i]=g;self.grant_reply(g)
 }
 // Private adapter operation, not a controller message.
 pub fn dispatch(&mut self,token:u64,now:u64)->Reply{
  if let Err(c)=self.check(self.policy.epoch(),now){return self.response(c);}
  self.reap(now);
  if self.pending.iter().any(|g|g.phase==DISPATCHED){return self.response(CAPACITY);}
  let Some(i)=self.pending.iter().position(|g|g.phase==RESERVED&&g.token==token)else{return self.response(EXPIRED);};
  if let Err(c)=self.context(now){return self.response(c);}
  if self.pending.iter().any(|g|g.phase==RESERVED&&g.token<token){return self.response(CAPACITY);}
  self.pending[i].phase=DISPATCHED;self.grant_reply(self.pending[i])
 }
 // Only a matching acknowledged effect can settle. Unknown effect keeps reservation and locks.
 pub fn settle(&mut self,token:u64,ack:Option<Reply>)->Reply{
  if self.locked!=0{return self.response(LOCKED);}
  let Some(i)=self.pending.iter().position(|g|g.phase==DISPATCHED&&g.token==token)else{self.lock();return self.response(UNCERTAIN);};
  let g=self.pending[i];
  let valid=ack.is_some_and(|a|a.code==OK&&a.epoch==self.policy.epoch()&&a.token==g.token&&a.subject==g.subject&&a.amount==g.amount&&a.revision==g.revision&&a.deadline==g.deadline&&a.total==self.spent[0]+self.spent[1]+g.amount);
  if !valid{self.lock();return self.response(UNCERTAIN);}
  self.spent[g.subject as usize]+=g.amount;self.release(i);
  self.grant_reply(g)
 }
 // Separate simulated actuator state. Only the authenticated guard may apply a grant.
 pub fn apply(&mut self,actor:u64,g:Reply,now:u64)->Reply{
  if actor!=self.policy.words[5]{return self.response(AUTH);}
  if let Err(c)=self.check(g.epoch,now){return self.response(c);}
  if g.code!=OK||g.subject>1||g.token==0||g.revision==0||g.amount==0||g.amount>self.policy.words[10]{return self.response(INVALID);}
  if g.token<=self.last_applied{return self.response(REPLAY);}
  if now>=g.deadline||g.deadline-now>self.policy.words[12]{return self.response(EXPIRED);}
  let s=g.subject as usize;
  let total=self.spent[0]+self.spent[1];
  if g.amount>self.policy.words[7+s]-self.spent[s]||g.amount>self.policy.words[9]-total{return self.response(BUDGET);}
  self.last_applied=g.token;self.spent[s]+=g.amount;
  Reply{total:total+g.amount,..g}
 }
 pub fn invariant(&self)->bool{
  let mut sums=[0u64;2];
  for g in &self.pending{if g.phase!=0{if g.subject>1||!matches!(g.phase,RESERVED|DISPATCHED){return false;}let s=g.subject as usize;let Some(v)=sums[s].checked_add(g.amount)else{return false;};sums[s]=v;}}
  sums==self.reserved&&self.spent[0].checked_add(self.reserved[0]).is_some_and(|v|v<=self.policy.words[7])&&self.spent[1].checked_add(self.reserved[1]).is_some_and(|v|v<=self.policy.words[8])&&self.spent.iter().chain(self.reserved.iter()).try_fold(0u64,|a,b|a.checked_add(*b)).is_some_and(|v|v<=self.policy.words[9])
 }
}
