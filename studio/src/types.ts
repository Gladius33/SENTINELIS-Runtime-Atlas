export type Facet='observed'|'declared'|'inferred'|'unknown';
export type GraphNode={node_id:string;kind:string;label:string;facet:Facet};
export type Relation={source_id:string;target_id:string;kind:string;facet:Facet};
export type GraphSnapshot={schema:'aegis.inventory/v1';target:string;nodes:GraphNode[];relations:Relation[];sections:{id:string;exit_code:number;output:string}[]};
