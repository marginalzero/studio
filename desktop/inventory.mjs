import {execFileSync} from "node:child_process"
import {readFileSync, writeFileSync} from "node:fs"
import {createHash} from "node:crypto"
import {basename} from "node:path"

const path=process.argv[2]
if(!path)throw Error("Supply a packaged file or executable")
const command=(exe,args)=>execFileSync(exe,args,{encoding:"utf8",maxBuffer:64*1024*1024}).trim()
const hash=name=>createHash("sha256").update(readFileSync(name)).digest("hex")
const rustc=command("rustc",["-vV"])
const platform=rustc.match(/^host: (.+)$/m)[1]
const manifest=JSON.parse(command("cargo",["metadata","--locked","--offline","--format-version","1","--filter-platform",platform]))
const lock=JSON.parse(readFileSync("ui/package-lock.json","utf8"))
const inventory={
 artifact:basename(path),sha256:hash(path),signing:"unverified",platform,rustc,node:process.version,
 locks:{"Cargo.lock":hash("Cargo.lock"),"package-lock.json":hash("ui/package-lock.json")},
 rust:manifest.packages.map(({name,version,license})=>({name,version,license:license??"Review required"})),
 npm:Object.entries(lock.packages).filter(([name])=>name).map(([name,item])=>({
 name:name.split("node_modules/").at(-1),version:item.version,license:item.license??"Review required"
 }))
}
writeFileSync(path+".inventory.json",JSON.stringify(inventory,null,2)+"\n")
