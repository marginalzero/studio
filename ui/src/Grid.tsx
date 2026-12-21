import {useEffect,useState} from "react"
import {call} from "./api"
import type {Column} from "./Explorer"
export type Cell={text:string;raw:string;state:string}
export type Series={name:string;tag:number;attribute:number;cells:Cell[]}
export type Page={rows:number;more:boolean;columns:Series[];query:string}
export type Preview={name:string;columns:string[];offset:number;limit:number}

const types=["mixed","boolean","guid","","byte","short","int","long","real","float","char","symbol","timestamp","month","date","datetime","timespan","minute","second","time"]
export function Grid({id,name,columns}:{id:string;name:string;columns:Column[]}){
 const [chosen,pick]=useState(()=>columns.map(c=>c.name).slice(0,12))
 const [offset,move]=useState(0)
 const [limit,resize]=useState(100)
 const [page,set]=useState<Page>()
 const [error,warn]=useState("")
 const [revision,refresh]=useState(0)
 useEffect(()=>{
  let active=true
  set(undefined);warn("")
  const spec:Preview={name,columns:chosen,limit,offset}
  if(!chosen.length)warn("Choose at least one column")
  else call<Page>("preview",{id,spec}).then(result=>{if(active)set(result)}).catch(e=>{if(active)warn(String(e))})
  return ()=>{active=false}
 },[id,name,chosen,limit,offset,revision])
 return <>
 <div className="actions">
 <details><summary>Columns · {chosen.length}</summary>
 <div className="options">{columns.map(c=><label key={c.name}>
 <input type="checkbox" checked={chosen.includes(c.name)} onChange={e=>{
  pick(e.target.checked?[...chosen,c.name]:chosen.filter(n=>n!==c.name));move(0)
 }}/>{c.name}</label>)}</div></details>
 <button onClick={()=>refresh(r=>r+1)}>Refresh</button>
 <label>Rows per page<select aria-label="Rows per page" value={limit} onChange={e=>{move(0);resize(+e.target.value)}}>
 {[2,25,100,500,1000].map(n=><option key={n}>{n}</option>)}</select></label>
 </div>
 <output>{error||(!page?"Loading rows…":page.rows?"":"No rows")}</output>
 {page&&<>
 <div className="scroll">
 <table aria-label={name}><thead><tr>{page.columns.map(c=><th key={c.name}>
 {c.name}{columns.find(f=>f.name===c.name)?.key?" · Key":""}<small>{types[c.tag]??"unknown"}</small></th>)}</tr></thead>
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
