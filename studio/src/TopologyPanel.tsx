import { warning } from './warnings'
import {PrivateError,usePresentation} from './presentation'
import {useState} from 'react';
import type {GraphSnapshot} from './types';
export type Annotation={id:string;attributes:Record<string,string>;sources:{section:string;line:number}[]};
export type Projection={source_snapshot_sha256:string;graph:GraphSnapshot;annotations:Annotation[];warnings:string[]};
type Diff={target:string;before_sha256:string;after_sha256:string;changes:{id:string;kind:string;before:string|null;after:string|null}[];warnings:string[]};
export async function topologyRequest<T>(path:string,body:unknown):Promise<T>{
 const s=await fetch('/api/session',{cache:'no-store'});if(!s.ok)throw Error('Local Studio service required');
 const {token}=await s.json();
 const r=await fetch(path,{method:'POST',headers:{'Content-Type':'application/json','X-Aegis-Token':token},body:JSON.stringify(body)});
 const v=await r.json();if(!r.ok)throw Error(v.error??'Request failed');return v as T;
}
export default function TopologyPanel({snapshot,onProjection,lang}:{snapshot:GraphSnapshot;onProjection:(p:Projection)=>void;lang:'en'|'fr'}){
 const t=(en:string,fr:string)=>lang==='en'?en:fr;
 const presenting=usePresentation()
 const [diff,setDiff]=useState<Diff|null>(null),[busy,setBusy]=useState(false),[error,setError]=useState('');
 async function run(f:()=>Promise<void>){setBusy(true);setError('');try{await f()}catch(e){setError(String(e))}finally{setBusy(false)}}
 return <section className="discover-panel"><h2>{t('Topology analysis','Analyse topologique')}</h2>
 <button disabled={busy} onClick={()=>void run(async()=>onProjection(await topologyRequest<Projection>('/api/topology',{snapshot})))}>{t('Enrich topology','Enrichir la topologie')}</button>
 <label>{t('Compare with previous inventory','Comparer avec un inventaire précédent')} <input disabled={busy} type="file" accept=".json,application/json" onChange={e=>{const f=e.target.files?.[0];if(f)void run(async()=>{setDiff(null);if(f.size>8388608)throw Error('Inventory too large');setDiff(await topologyRequest<Diff>('/api/topology/diff',{before:JSON.parse(await f.text()),after:snapshot}))})}}/></label>
 {error&&<PrivateError message={error} t={t}/>}{busy&&<p role="status">{t('Analyzing…','Analyse…')}</p>}
 {diff&&<><h3>{t('Observed differences','Différences observées')}</h3>{diff.warnings.map(w=><p key={w}>{warning(w,t)}</p>)}<p>{diff.changes.length} {t('comparisons','comparaisons')}</p>{!presenting&&<div className="diff-list">{diff.changes.slice(0,1000).map(c=><p key={c.id+'|'+c.kind}><code>{c.id}</code> · {c.kind} · {c.before??'—'} → {c.after??'—'}</p>)}</div>}{diff.changes.length>1000&&<p>{t('Display limited to 1000 rows','Affichage limité à 1 000 lignes')}</p>}</>}
 </section>
}
