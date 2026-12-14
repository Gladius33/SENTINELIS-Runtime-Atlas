'use strict';
const byId=id=>document.getElementById(id);
const ms=n=>(n/1e6).toFixed(3)+' ms';
function render(input){
 const r=analyzeChain(input);byId('graph').replaceChildren();byId('report').textContent=JSON.stringify(r,null,2);
 byId('status').textContent=r.status==='indeterminate'?'INDETERMINATE — '+r.reason:r.origin+' · '+r.status.toUpperCase()+' · '+ms(r.global_ns)+' / '+ms(r.global_budget_ns);
 r.stages.forEach((s,i)=>{if(i){const arrow=document.createElement('p');arrow.className='arrow';arrow.textContent='↓ declared event flow · handoff '+ms(s.transfer_or_release_ns);byId('graph').append(arrow)}const el=document.createElement('article');el.className=s.publication_late?'late':s.local_status;const h=document.createElement('h2');h.textContent=['Sensor','Controller','Simulated actuator'][i];const p=document.createElement('p');p.textContent=s.node_id+' · local '+s.local_status+' '+ms(s.local_ns)+' / '+ms(s.budget_ns)+(i===0?' · publication '+ms(s.publication_ns):'')+(r.first_observed_delay===s.node_id?' · FIRST OBSERVED DELAY':'')+(s.downstream_global_miss?' · downstream of observed delay; global miss':'');el.append(h,p);byId('graph').append(el)});
}
for(const mode of ['baseline','late','unknown','clock'])byId(mode).onclick=()=>render(chainFixture(mode));
byId('trace').onchange=async e=>{try{const f=e.target.files[0];if(!f)return;if(f.size>1048576)throw Error('Trace too large');render(JSON.parse(await f.text()))}catch(err){byId('graph').replaceChildren();byId('report').textContent='';byId('status').textContent='INDETERMINATE — '+String(err)}};
render(chainFixture('baseline'));
