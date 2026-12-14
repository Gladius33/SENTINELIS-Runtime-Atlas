// Explicit static asset allowlist: no raw traces or executables are served.
import {copyFile,mkdir} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import {join} from 'node:path';
const src=fileURLToPath(new URL('../../modules/deadline-inspector/ui/',import.meta.url));
const dest=fileURLToPath(new URL('../dist/deadline-inspector/',import.meta.url));
await mkdir(dest,{recursive:true});
for(const name of ["workbench.html","workbench.js","cycle-viewer.js","compare-viewer.js","demo-samples.js","compare-viewer.html","cycle-viewer.html","index.html","evidence-viewer.js","chain-viewer.html","chain-viewer.js","chain-analysis.js"])await copyFile(join(src,name),join(dest,name));
