const {test:unused}=require('node:test');
const test=require('node:test'),assert=require('node:assert/strict');
let analyzeChain,chainFixture;test.before(async()=>{({analyzeChain,chainFixture}=await import('./src/chain-analysis.mjs'))});
test('reference and propagation',()=>{const a=analyzeChain(chainFixture('baseline')),b=analyzeChain(chainFixture('late'));assert.equal(a.status,'pass');assert.equal(a.global_ns,55000000);assert.equal(b.status,'miss');assert.equal(b.global_ns,115000000);assert.equal(b.first_observed_delay,b.stages[0].node_id);assert.deepEqual(b.stages.map(x=>x.local_status),['late','on_time','on_time']);assert.ok(b.stages.slice(1).every(x=>x.downstream_global_miss));assert.equal(b.causality_proven,false)});
test('missing correlation and clock mismatch',()=>{for(const mode of ['unknown','clock']){const r=analyzeChain(chainFixture(mode));assert.equal(r.status,'indeterminate');assert.equal(r.first_observed_delay,null);assert.equal(r.global_ns,null)}});
test('transport gap is not a local fault',()=>{const a=chainFixture('baseline');for(const s of a.stages.slice(1)){s.received_ns+=60000000;s.finished_ns+=60000000}const r=analyzeChain(a);assert.equal(r.status,'miss');assert.equal(r.first_observed_delay,null);assert.ok(r.stages.every(s=>s.local_status==='on_time'))});
test('invalid chronology and boundary',()=>{const a=chainFixture('baseline');a.stages[1].received_ns=0;assert.equal(analyzeChain(a).status,'indeterminate');const b=chainFixture('baseline');b.global_budget_ns=55000000;assert.equal(analyzeChain(b).status,'pass')});

// A release delay can exhaust the publication budget even when every local
// duration is within budget. Keep it distinct from a delay between stages.
test('late publication with three on-time stages projects onto the example conveyor', () => {
  const graph = require('../examples/conveyor.synthetic.json')
  const trace = chainFixture('baseline')
  for (const stage of trace.stages) {
    stage.received_ns += 60_000_000
    stage.finished_ns += 60_000_000
    const matches = graph.nodes.filter(n => n.node_id === stage.node_id)
    assert.equal(matches.length, 1)
    assert.equal(matches[0].facet, 'declared')
  }
  const report = analyzeChain(trace)
  assert.equal(report.status, 'miss')
  assert.equal(report.global_ns, 115_000_000)
  assert.equal(report.stages[0].publication_ns, 75_000_000)
  assert.equal(report.first_observed_delay, trace.stages[0].node_id)
  assert.ok(report.stages.every(s => s.local_status === 'on_time'))
  assert.deepEqual(report.stages.map(s => s.downstream_global_miss), [false, true, true])
  assert.equal(report.causality_proven, false)
})

test('a different event or a repeated stage cannot support a projection', () => {
  for (const key of ['correlation_id', 'node_id']) {
    const trace = chainFixture('baseline')
    trace.stages[2][key] = key === 'node_id' ? trace.stages[1].node_id : 'event-2'
    const report = analyzeChain(trace)
    assert.equal(report.status, 'indeterminate')
    assert.equal(report.global_ns, null)
    assert.equal(report.first_observed_delay, null)
    assert.deepEqual(report.stages, [])
  }
})
