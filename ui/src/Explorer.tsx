import {useRef,useState} from "react"
import {call} from "./api"
type ObjectInfo={name:string;keyed:boolean|null;reason?:string}
export type Column={name:string;kind:string;key:boolean;attr:string;meaning:string}
export function Explorer({id}:{id:string}){
 const [objects,show]=useState<ObjectInfo[]|null>(null)
 const [query,edit]=useState("")
 const [name,choose]=useState("")
 const [columns,describe]=useState<Column[]>([])
 const [error,warn]=useState("")
 const revision=useRef(0)
 async function list(){
  const rev=++revision.current
  warn("Loading catalog…")
  try{
   const items=await call<ObjectInfo[]>("catalog",{id})
   if(rev===revision.current){show(items);warn(items.length?"":"No tables")}
  }catch(e){if(rev===revision.current)warn(String(e))}
 }
 async function open(next:string){
  const rev=++revision.current
  choose(next);describe([]);warn("Reading schema…")
  try{
   const cols=await call<Column[]>("describe",{id,name:next})
   if(rev===revision.current){describe(cols);warn("")}
  }catch(e){if(rev===revision.current)warn(String(e))}
 }
 return <div className="explorer">
 <nav>
 <button onClick={list} aria-expanded={!!objects}>Tables</button>
 {objects?.map(o=><div key={o.name}>
 <button onClick={()=>open(o.name)} aria-pressed={name===o.name} disabled={!!o.reason}>{o.name}{o.keyed?" · Keyed":""}</button>
 {o.reason&&<small>{o.reason}</small>}</div>)}
 <label>Qualified table<input placeholder=".namespace.table" value={query} onChange={e=>edit(e.target.value)} onKeyDown={e=>{if(e.key==="Enter")open(query)}}/></label>
 <button onClick={()=>open(query)} disabled={!query}>Inspect</button>
 </nav>
 <section className="pane">
 <output>{error}</output>
 {name?<><h2>{name}</h2><div className="actions"><button aria-pressed onClick={()=>open(name)}>Schema</button></div>
 <table><thead><tr>{["Column","q type","Role","Attribute"].map(c=><th key={c}>{c}</th>)}</tr></thead>
 <tbody>{columns.map(c=><tr key={c.name}><td>{c.name}</td><td>{c.kind}</td><td>{c.key?"Key":"Value"}</td><td>{c.attr} {c.meaning}</td></tr>)}</tbody></table>
 </>:<p>Open Tables or enter a fully qualified table name.</p>}
 </section></div>
}
