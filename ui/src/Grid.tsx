import {Chart} from "./Chart"
import {Export} from "./Export"
import {useEffect,useRef,useState} from "react"
import {call} from "./api"
import type {Column} from "./Explorer"
export type Cell={text:string;raw:string;state:string}
export type Series={name:string;tag:number;attribute:number;cells:Cell[]}
export type Page={rows:number;more:boolean;columns:Series[];query:string}
type Filter={column:string;kind:string;op:string;value:string}
type Sort={column:string;descending:boolean}
export type Preview={name:string;columns:string[];offset:number;limit:number;filters:Filter[];sort?:Sort}

type Layout={chosen:string[];widths:Record<string,number>}
const layouts=new Map<string,Layout>()
export const types=["mixed","boolean","guid","","byte","short","int","long","real","float","char","symbol","timestamp","month","date","datetime","timespan","minute","second","time"]
export function Grid({id,name,columns,openQ}:{openQ:(text:string)=>void;id:string;name:string;columns:Column[]}){
 const key=JSON.stringify([id,name,columns])
 const [chosen,pick]=useState(()=>layouts.get(key)?.chosen??columns.map(c=>c.name).slice(0,12))
 const [widths,width]=useState<Record<string,number>>(()=>layouts.get(key)?.widths??{})
 const [first,scroll]=useState(0)
 const [detail,inspect]=useState<{row:number;column:Series}>()
 const dialog=useRef<HTMLDialogElement>(null)
 const anchor=useRef<HTMLElement|null>(null)
 useEffect(()=>{
  if(layouts.size>=100)layouts.delete(layouts.keys().next().value!)
  layouts.set(key,{chosen,widths})
 },[key,chosen,widths])
 useEffect(()=>{if(detail)dialog.current?.showModal()},[detail])
 function left(index:number){
  const next=chosen.slice()
  next.splice(index-1,0,...next.splice(index,1));pick(next)
 }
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
  set(undefined);warn("");scroll(0);inspect(undefined)
  const spec:Preview={name,columns:chosen,limit,offset,filters,sort}
  if(!chosen.length)warn("Choose at least one column")
  else call<Page>("preview",{id,spec}).then(result=>{if(active)set(result)}).catch(e=>{if(active)warn(String(e))})
  return ()=>{active=false}
 },[id,name,chosen,limit,offset,revision,filters,sort])
 return <>
 <div className="actions">
 <details><summary>Columns · {chosen.length}</summary>
 <div className="options">
 <button onClick={()=>{pick(columns.map(c=>c.name).slice(0,12));width({});order(undefined)}}>Reset layout</button>
 {columns.map(c=><div key={c.name} className="actions"><label>
 <input type="checkbox" checked={chosen.includes(c.name)} onChange={e=>{
  if(sort?.column===c.name)order(undefined)
  pick(e.target.checked?[...chosen,c.name]:chosen.filter(n=>n!==c.name));move(0)
 }}/>{c.name}</label>
 {chosen.includes(c.name)&&<>
 <button aria-label={"Move "+c.name+" left"} disabled={chosen.indexOf(c.name)===0} onClick={()=>left(chosen.indexOf(c.name))}>←</button>
 <input aria-label={"Width "+c.name} type="number" min={65} max={640} value={widths[c.name]??120} onChange={e=>width({...widths,[c.name]:Math.max(65,Math.min(640,+e.target.value))})}/>
 </>}</div>)}</div></details>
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
 <div className="scroll" onScroll={e=>scroll(Math.max(0,Math.floor(e.currentTarget.scrollTop/39)-8))}>
 <table aria-label={name} aria-rowcount={page.rows+1}><thead><tr>{page.columns.map(c=><th key={c.name} style={{minWidth:widths[c.name]}}>
 <button aria-label={"Sort "+c.name} onClick={()=>{
 order(sort?.column===c.name?(sort.descending?undefined:{column:c.name,descending:true}):{column:c.name,descending:false});move(0)
 }}>{c.name}{sort?.column===c.name?(sort.descending?" ↓":" ↑"):""}</button>{columns.find(f=>f.name===c.name)?.key?" · Key":""}<small>{types[c.tag]??"unknown"}</small></th>)}</tr></thead>
 <tbody>
 {first>0&&<tr aria-hidden><td colSpan={page.columns.length} style={{height:first*39,padding:0}}/></tr>}
 {Array.from({length:Math.max(0,Math.min(60,page.rows-first))},(_,j)=>j+first).map(i=><tr key={offset+i} aria-rowindex={i+2}>
 {page.columns.map(c=><td key={c.name} tabIndex={0} title={c.cells[i].state}
 aria-description={"Row "+(offset+i+1)+", "+c.name+", "+types[c.tag]}
 aria-expanded={detail?.row===i&&detail.column===c}
 onDoubleClick={e=>{anchor.current=e.currentTarget;inspect({row:i,column:c})}}
 onKeyDown={e=>{
 if(e.key==="Enter"){anchor.current=e.currentTarget;inspect({row:i,column:c})}
 if((e.metaKey||e.ctrlKey)&&e.key==="c"){e.preventDefault();void navigator.clipboard.writeText(c.cells[i].text)}
 }}>{c.cells[i].text}</td>)}
 </tr>)}
 {first+60<page.rows&&<tr aria-hidden><td colSpan={page.columns.length} style={{height:(page.rows-first-60)*39,padding:0}}/></tr>}
 </tbody></table>
 </div>
 {detail&&<dialog ref={dialog} onClose={()=>{inspect(undefined);anchor.current?.focus()}} aria-label="Cell details">
 <h2>{detail.column.name} · Row {offset+detail.row+1}</h2>
 <p>{types[detail.column.tag]} · {detail.column.cells[detail.row].state}</p>
 <pre>{detail.column.cells[detail.row].text}</pre>
 <details><summary>Exact bytes</summary><pre>{detail.column.cells[detail.row].raw}</pre></details>
 <button onClick={()=>dialog.current?.close()}>Close</button></dialog>}
 <div className="actions pager"><small>Live · {page.rows?offset+1:0}–{offset+page.rows} · total unknown</small>
 <button disabled={!offset} onClick={()=>move(offset-limit)}>Previous</button>
 <button disabled={!page.more} onClick={()=>move(offset+limit)}>Next</button></div>
 <button onClick={()=>openQ(page.query)}>Open q</button>
 <Export id={id} spec={{name,columns:chosen,limit,offset,filters,sort}} page={page} keys={columns.filter(c=>c.key&&chosen.includes(c.name)).map(c=>c.name)}/>
 <Chart id={id} page={page} spec={{name,columns:chosen,limit,offset,filters,sort}}/>
 <details><summary>Generated q</summary><pre>{page.query}</pre></details>
 </>}
 </>
}
