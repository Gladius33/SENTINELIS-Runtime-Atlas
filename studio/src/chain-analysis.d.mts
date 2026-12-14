export type Stage={node_id:string;received_ns:number;finished_ns:number;local_ns:number;budget_ns:number;local_status:'late'|'on_time';publication_ns:number|null;publication_late:boolean;transfer_or_release_ns:number;downstream_of_observed_delay:boolean;downstream_global_miss:boolean};
export type Report={schema:string;status:'pass'|'miss'|'indeterminate';reason?:string;origin?:string;global_ns:number|null;global_budget_ns?:number;global_overrun_ns?:number;first_observed_delay:string|null;stages:Stage[];causality_proven:false};
export function analyzeChain(input:unknown):Report;
export function chainFixture(mode:string):unknown;
