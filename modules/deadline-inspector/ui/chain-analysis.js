/* Lab-only application trace analysis. No kernel-causality claim. */
function analyzeChain(input) {
 const unknown=reason=>({schema:"qnx.chain-report/v1",status:"indeterminate",reason,first_observed_delay:null,global_ns:null,stages:[],causality_proven:false});
 const integer=x=>Number.isSafeInteger(x)&&x>=0;
 const ident=x=>typeof x==="string"&&/^[a-zA-Z0-9_.:-]{1,128}$/.test(x);
 const ids=["lab:l1-conv-m1-presence1","lab:l1-conv-m1-plc","lab:l1-conv-m1-drive"];
 if(!input||input.schema!=="qnx.chain-trace/v1"||!["synthetic","host-posix","qnx8-application"].includes(input.origin)||!ident(input.run_id)||!ident(input.correlation_id)||!ident(input.clock_domain)||!integer(input.expected_ns)||!integer(input.global_budget_ns)||!integer(input.publication_budget_ns)||!Array.isArray(input.stages)||input.stages.length!==3)return unknown("missing or invalid trace metadata");
 let previous=input.expected_ns;const stages=[];
 for(let i=0;i<3;i++){
  const s=input.stages[i];
  if(!s||s.node_id!==ids[i]||s.correlation_id!==input.correlation_id||s.clock_domain!==input.clock_domain)return unknown("correlation or clock domain mismatch");
  if(!integer(s.received_ns)||!integer(s.finished_ns)||!integer(s.budget_ns)||s.received_ns<previous||s.finished_ns<s.received_ns)return unknown("missing or non-monotonic timestamps");
  const local=s.finished_ns-s.received_ns;
  const publication=i===0?s.finished_ns-input.expected_ns:null;
  const publication_late=publication!==null&&publication>input.publication_budget_ns;
  stages.push({node_id:s.node_id,received_ns:s.received_ns,finished_ns:s.finished_ns,local_ns:local,budget_ns:s.budget_ns,local_status:local>s.budget_ns?"late":"on_time",publication_ns:publication,publication_late,transfer_or_release_ns:s.received_ns-previous});
  previous=s.finished_ns;
 }
 const global_ns=previous-input.expected_ns;
 const first=stages.findIndex(s=>s.local_status==="late"||s.publication_late);
 return {schema:"qnx.chain-report/v1",origin:input.origin,run_id:input.run_id,correlation_id:input.correlation_id,status:global_ns>input.global_budget_ns?"miss":"pass",global_ns,global_budget_ns:input.global_budget_ns,global_overrun_ns:Math.max(0,global_ns-input.global_budget_ns),first_observed_delay:first<0?null:stages[first].node_id,stages:stages.map((s,i)=>({...s,downstream_of_observed_delay:first>=0&&i>first,downstream_global_miss:global_ns>input.global_budget_ns&&first>=0&&i>first})),causality_proven:false};
}
function chainFixture(mode) {
 const late=mode==="late", end=late?75000000:15000000;
 const trace={schema:"qnx.chain-trace/v1",origin:"synthetic",run_id:"fixture-"+mode,correlation_id:"event-1",clock_domain:"synthetic-monotonic-1",expected_ns:0,global_budget_ns:100000000,publication_budget_ns:20000000,stages:["lab:l1-conv-m1-presence1","lab:l1-conv-m1-plc","lab:l1-conv-m1-drive"].map((node_id,i)=>({node_id,correlation_id:"event-1",clock_domain:"synthetic-monotonic-1",received_ns:[0,end,end+20000000][i],finished_ns:[end,end+20000000,end+40000000][i],budget_ns:[20000000,30000000,30000000][i]}))};
 if(mode==="unknown")delete trace.stages[1].correlation_id;
 if(mode==="clock")trace.stages[1].clock_domain="other";
 return trace;
}

if(typeof module!=='undefined'&&module.exports)module.exports={analyzeChain,chainFixture};
