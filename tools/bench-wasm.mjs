import {readFileSync} from "node:fs";
import {createHash} from "node:crypto";
import {pathToFileURL} from "node:url";
if (process.argv.length !== 5) throw Error("Supply sdocx.mjs, sdocx_bg.wasm and an SDOCX file");
const {default:init,DocumentSession}=await import(pathToFileURL(process.argv[2]).href);
const wasm=readFileSync(process.argv[3]),bytes=readFileSync(process.argv[4]);
const start=performance.now();
await init({module_or_path:wasm});
const initialized=performance.now();
const doc=new DocumentSession(bytes),pages=doc.page_count;
const open=performance.now()-initialized,rows=[];
for(const mode of ['auto','light','dark']){
 for(let i=0;i<pages;i++){
  const t=performance.now();
  const svg=doc.render_svg(i,mode),ms=performance.now()-t;
  rows.push([mode,i,ms,svg.length,createHash('sha256').update(svg).digest('hex')]);
 }
}
console.log(JSON.stringify({init:initialized-start,open,pages,rows}));
