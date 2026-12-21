import {useEffect,useState} from "react"
import {call} from "./api"
import type {Column} from "./Explorer"
export type Cell={text:string;raw:string;state:string}
export type Series={name:string;tag:number;attribute:number;cells:Cell[]}
export type Page={rows:number;more:boolean;columns:Series[];query:string}
type Filter={column:string;kind:string;op:string;value:string}
type Sort={column:string;descending:boolean}
export type Preview={name:string;columns:string[];offset:number;limit:number;filters:Filter[];sort?:Sort}

const types=["mixed","boolean","guid","","byte","short","int","long","real","float","char","symbol","timestamp","month","date","datetime","timespan","minute","second","time"]
export function Grid({id,name,columns}:{id:string;name:string;columns:Column[]}){
 const [chosen,pick]=useState(()=>columns.map(c=>c.name).slice(0,12))
 const [filters,apply]=useState<Filter[]>([])
 const [sort,order]=useState<Sort>()
 const [field,select]=useState(columns[0].name)
 const [op,compare]=useState("=")
 const [value,edit]=useState("")
 const [offset,move]=useState(0)
 const [limit,resize]=useState(100)
 const [page,set]=useState<Page>()
 const [error,warn]=useState("")
 const [revision,refresh]=useState(0)
 useEffect(()=>{
  let active=true
  set(undefined);warn("")
  const spec:Preview={name,columns:chosen,limit,offset,filters,sort}
  if(!chosen.length)warn("Choose at least one column")
  else call<Page>("preview",{id,spec}).then(result=>{if(active)set(result)}).catch(e=>{if(active)warn(String(e))})
  return ()=>{active=false}
 },[id,name,chosen,limit,offset,revision,filters,sort])
 return <>
 <div className="actions">
 <details><summary>Columns · {chosen.length}</summary>
 <div className="options">{columns.map(c=><label key={c.name}>
 <input type="checkbox" checked={chosen.includes(c.name)} onChange={e=>{
  if(sort?.column===c.name)order(undefined)
  pick(e.target.checked?[...chosen,c.name]:chosen.filter(n=>n!==c.name));move(0)
 }}/>{c.name}</label>)}</div></details>
 <button onClick={()=>refresh(r=>r+1)}>Refresh</button>
 <label>Rows per page<select aria-label="Rows per page" value={limit} onChange={e=>{move(0);resize(+e.target.value)}}>
 {[2,25,100,500,1000].map(n=><option key={n}>{n}</option>)}</select></label>
 </div>
 <div className="actions filters">
 <select aria-label="Filter column" value={field} onChange={e=>select(e.target.value)}>
 {columns.map(c=><option key={c.name}>{c.name}</option>)}</select>
 <select aria-label="Operator" value={op} onChange={e=>compare(e.target.value)}>
 {["=","<>","<",">","<=",">="].map(o=><option key={o}>{o}</option>)}</select>
 <input aria-label="Filter value" placeholder="Value" value={value} onChange={e=>edit(e.target.value)}/>
 <button className="primary" onClick={()=>{
 const kind=columns.find(c=>c.name===field)!.kind
 apply([...filters,{column:field,kind,op,value}]);move(0);edit("")
 }}>Apply</button>
 {!!filters.length&&<button onClick={()=>{apply([]);move(0)}}>Clear filters</button>}
 </div>
 <div className="actions">{filters.map((f,i)=><button key={i} onClick={()=>{apply(filters.filter((_,k)=>k!==i));move(0)}}>{f.column} {f.op} {f.value} ×</button>)}</div>
 <output>{error||(!page?"Loading rows…":page.rows?"":"No rows")}</output>
 {page&&<>
 <div className="scroll">
 <table aria-label={name}><thead><tr>{page.columns.map(c=><th key={c.name}>
 <button aria-label={"Sort "+c.name} onClick={()=>{
 order(sort?.column===c.name?(sort.descending?undefined:{column:c.name,descending:true}):{column:c.name,descending:false});move(0)
 }}>{c.name}{sort?.column===c.name?(sort.descending?" ↓":" ↑"):""}</button>{columns.find(f=>f.name===c.name)?.key?" · Key":""}<small>{types[c.tag]??"unknown"}</small></th>)}</tr></thead>
 <tbody>{Array.from({length:page.rows},(_,i)=><tr key={offset+i}>
 {page.columns.map(c=><td key={c.name} tabIndex={0} title={c.cells[i].state} onKeyDown={e=>{
 if((e.metaKey||e.ctrlKey)&&e.key==="c"){e.preventDefault();void navigator.clipboard.writeText(c.cells[i].text)}
 }}>{c.cells[i].text}</td>)}
 </tr>)}</tbody></table>
 </div>
 <div className="actions pager"><small>Live · {page.rows?offset+1:0}–{offset+page.rows} · total unknown</small>
 <button disabled={!offset} onClick={()=>move(offset-limit)}>Previous</button>
 <button disabled={!page.more} onClick={()=>move(offset+limit)}>Next</button></div>
 <details><summary>Generated q</summary><pre>{page.query}</pre></details>
 </>}
 </>
}
