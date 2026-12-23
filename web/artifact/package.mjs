// Package a NITRO GLB as a portable one-file inspector. No network at runtime.
import {build} from 'vite';
import {readFile,writeFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
const [input,output]=process.argv.slice(2);
if(!input||!output)throw Error('Usage: node web/artifact/package.mjs scene.glb scene.html');
const file=name=>fileURLToPath(new URL(name,import.meta.url));
const result=await build({configFile:false,build:{write:false,lib:{entry:file('viewer.js'),name:'NitroArtifact',formats:['iife']}}});
const script=(Array.isArray(result)?result[0]:result).output[0].code;
const license=await readFile(file('../node_modules/three/LICENSE'),'utf8');
const html=await readFile(file('viewer.html'),'utf8');
await writeFile(output,html+'<!-- '+license+' -->\n<script id="data" type="application/octet-stream">'+(input==='--template'?'__NITRO_GLB__':(await readFile(input)).toString('base64'))+'</script><script>'+script.replaceAll('</script','<\\/script')+'</script>');
