#![cfg_attr(any(target_os="qnx",target_os="nto"),no_std)]
use aegis_runtime::{State,Policy,Reply,POLICY_BYTES,OK,INVALID};
#[cfg(any(target_os="qnx",target_os="nto"))]
#[panic_handler]
fn panic(_: &core::panic::PanicInfo<'_>)->!{
 extern "C"{fn abort()->!;}
 // C runtime abort, never continue after an invariant panic.
 unsafe{abort()}
}
#[no_mangle]pub extern "C" fn aegis_state_size()->usize{core::mem::size_of::<State>()}
#[no_mangle]pub extern "C" fn aegis_state_align()->usize{core::mem::align_of::<State>()}
// References are trusted C adapter buffers with correct size/alignment and exclusive ownership.
// Never expose this ABI directly to untrusted IPC.
#[no_mangle]pub extern "C" fn aegis_init(s:&mut State,p:&[u8;POLICY_BYTES],k:&[u8;32],sig:&[u8;64])->u64{
 *s=State::empty();let Some(policy)=Policy::verify(p,k,sig)else{return INVALID;};
 let Some(state)=State::start(policy)else{return INVALID;};*s=state;OK
}
#[no_mangle]pub extern "C" fn aegis_observe(s:&mut State,a:u64,e:u64,q:u64,v:u64,n:u64)->Reply{s.observe(a,e,q,v,n)}
#[no_mangle]pub extern "C" fn aegis_reserve(s:&mut State,a:u64,e:u64,q:u64,v:u64,n:u64)->Reply{s.reserve(a,e,q,v,n)}
#[no_mangle]pub extern "C" fn aegis_dispatch(s:&mut State,t:u64,n:u64)->Reply{s.dispatch(t,n)}
#[no_mangle]pub extern "C" fn aegis_settle(s:&mut State,t:u64,known:u64,ack:Reply)->Reply{s.settle(t,if known==1{Some(ack)}else{None})}
#[no_mangle]pub extern "C" fn aegis_apply(s:&mut State,a:u64,g:Reply,n:u64)->Reply{s.apply(a,g,n)}
#[no_mangle]pub extern "C" fn aegis_lock(s:&mut State){s.lock()}
#[no_mangle]pub extern "C" fn aegis_invariant(s:&State)->u64{u64::from(s.invariant())}
