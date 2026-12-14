"use strict";
const test = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');
const vm = require('node:vm');
const ROOT = path.resolve(__dirname, '..', '..');
const ui = path.join(ROOT, 'ui');
const code = fs.readFileSync(path.join(ui, 'demo-samples.js'), 'utf8');

function embedded() {
  const context = {window: Object.create(null)};
  vm.runInNewContext(code, context, {timeout: 1500, filename: 'ui/demo-samples.js'});
  return context.window.DeadlineDemoSamples;
}

test('opening source ui/workbench.html provides genuine public QNX 4+4 cycles without building a distribution', () => {
  const samples = embedded();
  assert.ok(samples && typeof samples === 'object', 'Source-tree app must not start with null samples');
  const cv = require('../../ui/cycle-viewer.js');
  const compare = require('../../ui/compare-viewer.js');
  const before = cv.validateAssociation(samples.baseline);
  const after = cv.validateAssociation(samples.degraded);
  const pair = compare.compareAssociations(before, after);
  assert.equal(pair.before.cycles, 4);
  assert.equal(pair.after.cycles, 4);
  assert.equal(pair.before.misses, 0);
  assert.equal(pair.after.misses, 4);
  assert.equal(pair.reply_delivery_proven, false);
  assert.equal(pair.deadline_causality_proven, false);
});

test('source tree supplies valid real public QNX IPC evidence, not an empty placeholder', () => {
  const samples = embedded();
  const ipc = require('../../ui/evidence-viewer.js');
  const data = ipc.validateEvidence(samples.ipc);
  assert.equal(data.schema, 'deadline-inspector.qnx-ipc-evidence.v1');
  assert.equal(data.reply_calls.length, 4);
  assert.equal(data.successful_reply_delivery_confirmed, false);
});

test('all four source-tree HTML entries load the same embedded samples BEFORE view initialization', () => {
  for (const page of ['workbench.html','compare-viewer.html','cycle-viewer.html','index.html']) {
    const text = fs.readFileSync(path.join(ui, page), 'utf8');
    const scripts = [...text.matchAll(/<script\s+src=["'](?:\.\/)?([^"']+)["'][^>]*>/g)].map(x=>x[1]);
    const starter = scripts.indexOf('demo-samples.js');
    assert.notEqual(starter,-1,`${page} is missing source-tree QNX samples`);
    const view = page === 'workbench.html' ? 'workbench.js' : page === 'compare-viewer.html' ? 'compare-viewer.js' : page === 'cycle-viewer.html' ? 'cycle-viewer.js' : 'evidence-viewer.js';
    assert.ok(scripts.indexOf(view)>starter,`${page} starts app before loading public samples`);
    assert.ok(!text.includes('fetch("demo-samples.js")'),`${page} must work under file://`);
  }
});

test('the checked-in public samples must not embed original full 100+100-cycle QNX traces or credential markers', () => {
  const samples = embedded();
  for(const run of [samples.baseline,samples.degraded]) assert.equal(run.cycles.length,4);
  assert.ok(code.length < 512*1024, 'embedded samples unexpectedly oversized');
  for(const secret of ['-----BEGIN' + ' PRIVATE KEY-----','ghp_','github_pat_','QNX_TARGET=', 'QNX_HOST=', 'Authorization: Bearer']) {
    assert.equal(code.includes(secret),false,`Possible forbidden sample content: ${secret}`);
  }
});