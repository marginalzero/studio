import {Grid} from "./Grid"
import {useRef,useState} from "react"
import {call} from "./api"
type Descriptor={kind:string;count:string|null;limitation:string;data:unknown[]}
type ObjectInfo={name:string;keyed:boolean|null;reason?:string}
export type Column={name:string;kind:string;key:boolean;attr:string;meaning:string}
export function Explorer({id,openQ}:{id:string;openQ:(text:string)=>void}){
 const [objects,show]=useState<ObjectInfo[]|null>(null)
 const [query,edit]=useState("")
 const [name,choose]=useState("")
 const [columns,describe]=useState<Column[]>([])
 const [error,warn]=useState("")
 const [info,details]=useState<Descriptor>()
 const [prefix,filter]=useState("")
 const [offset,move]=useState(0)
 const [data,view]=useState(true)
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
  view(true);details(undefined);choose(next);describe([]);warn("Reading schema…")
  try{
   const cols=await call<Column[]>("describe",{id,name:next})
   if(rev===revision.current){describe(cols);warn("")}
  }catch(e){if(rev===revision.current)warn(String(e))}
 }
 async function inspect(next:string,offset:number|null){
   const rev=++revision.current
   choose(next);describe([]);details(undefined);warn("Reading descriptor…")
   try{
    const d=await call<Descriptor>("inspect",{id,name:next,offset})
    if(rev===revision.current){details(d);move(offset??0);warn("")}
   }catch(e){if(rev===revision.current)warn(String(e))}
 }
 return <div className="explorer">
 <nav>
 <button onClick={list} aria-expanded={!!objects}>Tables</button>
 {objects&&<label>Search tables<input value={prefix} onChange={e=>filter(e.target.value)}/></label>}
 {objects?.filter(o=>o.name.startsWith(prefix)).map(o=><div key={o.name}>
 <button onClick={()=>open(o.name)} aria-pressed={name===o.name} disabled={!!o.reason}>{o.name}{o.keyed?" · Keyed":""}</button>
 {o.reason&&<small>{o.reason}</small>}</div>)}
 <label>Qualified table<input placeholder=".namespace.table" value={query} onChange={e=>edit(e.target.value)} onKeyDown={e=>{if(e.key==="Enter")open(query)}}/></label>
 <button onClick={()=>open(query)} disabled={!query}>Inspect</button>
 <button onClick={()=>inspect(query,null)} disabled={!query}>Describe root object</button>
 </nav>
 <section className="pane">
 <output>{error}</output>
 {info?<><h2>{name} · {info.kind}</h2><p>{info.limitation}</p>
 {info.count&&<div className="actions">{info.count} items
 <button disabled={offset===0} onClick={()=>inspect(name,offset-25)}>Previous</button>
 <button disabled={info.data.length?offset+25>=Number(info.count):info.count==="0"} onClick={()=>inspect(name,info.data.length?offset+25:0)}>{info.data.length?"Next":"Expand"}</button></div>}
 {info.data.length>0&&<pre>{JSON.stringify(info.data,null,2)}</pre>}</>:name?<><h2>{name}</h2><div className="actions"><button aria-pressed={data} onClick={()=>view(true)}>Data</button><button aria-pressed={!data} onClick={()=>view(false)}>Schema</button><button onClick={()=>open(name)}>Reload schema</button></div>
 {data?(columns.length>0&&<Grid openQ={openQ} key={name} id={id} name={name} columns={columns}/>):<table><thead><tr>{["Column","q type","Role","Attribute"].map(c=><th key={c}>{c}</th>)}</tr></thead>
 <tbody>{columns.map(c=><tr key={c.name}><td>{c.name}</td><td>{c.kind}</td><td>{c.key?"Key":"Value"}</td><td>{c.attr} {c.meaning}</td></tr>)}</tbody></table>}
 </>:<p>Open Tables or enter a fully qualified table name.</p>}
 {name&&!info&&<small>Storage layout, partitions and generation unavailable on this connection.</small>}
 </section></div>
}
