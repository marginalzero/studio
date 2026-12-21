import {useState,useRef} from "react"
import type {Page,Preview} from "./Grid"
import {call} from "./api"
import {sample} from "./plot"

function ns(raw:string){
 const word=BigInt("0x"+(raw.match(/../g)??[]).reverse().join(""))
 return BigInt.asIntN(64,word)
}
export function Chart({id,page,spec}:{id:string;page:Page;spec:Preview}){
 const [x,axis]=useState(page.columns[0].name)
 const [y,measure]=useState(page.columns.at(-1)!.name)
 const [type,draw]=useState("Line")
 const [source,show]=useState<Page>()
 const [error,warn]=useState("")
 const [range,zoom]=useState<[number,number]>([0,100])
 const [open,toggle]=useState(false)
 const rev=useRef(0)
 const numeric=(key:string)=>[4,5,6,7,8,9].includes(page.columns.find(c=>c.name===key)?.tag??0)
 async function plot(){
  const job=++rev.current
  show(undefined);warn("Loading…");zoom([0,100])
  try{
   const result=await call<Page>("preview",{id,spec:{...spec,offset:0,limit:1000}})
   if(job===rev.current){show(result);warn(result.more?"First 1,000 matches · Live":"Live results")}
  }catch(e){if(job===rev.current)warn(String(e))}
 }
 const a=source?.columns.find(c=>c.name===x)
 const b=source?.columns.find(c=>c.name===y)
 const origin=a?.tag===12?a.cells.find(c=>c.state==="value"):null
 const points=sample((a&&b?a.cells.flatMap((c,i)=>{
  if(c.state!=="value")return []
  const value=b.cells[i]
  const horizontal=origin?Number(ns(c.raw)-ns(origin.raw)):Number(c.text)
  if(!Number.isFinite(horizontal))return []
  return [{x:horizontal,y:value.state==="value"&&Number.isFinite(+value.text)?+value.text:null,label:c.text+" · "+value.text}]
 }):[]).filter((_,i,list)=>i*100>=range[0]*list.length&&i*100<range[1]*list.length))
 const xs=points.map(p=>p.x),ys=points.flatMap(p=>p.y===null?[]:[p.y])
 const xmin=Math.min(...xs),xmax=Math.max(...xs),ymin=Math.min(...ys),ymax=Math.max(...ys)
 const px=(n:number)=>50+620*(n-xmin)/(xmax-xmin||1)
 const py=(n:number)=>182-154*(n-ymin)/(ymax-ymin||1)
 const options=page.columns.map(c=><option key={c.name}>{c.name}</option>)
 if(!open)return <button onClick={()=>toggle(true)}>Chart</button>
 return <section className="plot">
 <div className="actions filters">
 <label>Horizontal field<select aria-label="Horizontal field" value={x} onChange={e=>axis(e.target.value)}>{options}</select></label>
 <label>Measure<select aria-label="Measure" value={y} onChange={e=>measure(e.target.value)}>{options}</select></label>
 <select aria-label="Chart type" value={type} onChange={e=>draw(e.target.value)}>{["Line","Bar","Scatter"].map(n=><option key={n}>{n}</option>)}</select>
 <button onClick={plot}>Plot matching rows</button>
 <button onClick={()=>{toggle(false);show(undefined);rev.current++}}>Close chart</button></div>
 {!numeric(y)?<p>Choose a numeric measure</p>:!numeric(x)&&!page.columns.some(c=>c.name===x&&c.tag===12)?<p>Choose a timestamp or numeric horizontal field</p>:<>
 <small>{error}</small>
 {ys.length>0?<><svg role="img" aria-label={y+" by "+x} viewBox="0 0 720 222">
 {[ymin,(ymax+ymin)/2,ymax].map((n,i)=><g key={i}><line stroke="var(--line)" x1={50} y1={py(n)} x2={670} y2={py(n)}/><text x={42} textAnchor="end" y={py(n)+4}>{+n.toPrecision(4)}</text></g>)}
 {points.map((p,i)=>{
 if(p.y===null)return null
 const prev=points[i-1]
 return <g key={i} fill="currentColor">
 {type==="Line"&&prev&&prev.y!==null&&<line stroke="currentColor" strokeWidth="2" x1={px(prev.x)} x2={px(p.x)} y1={py(prev.y)} y2={py(p.y)}/>}
 {type==="Bar"?<rect x={px(p.x)-5} width="10" y={py(p.y)} height={185-py(p.y)}><title>{p.label}</title></rect>:<circle cx={px(p.x)} cy={py(p.y)} r={4}><title>{p.label}</title></circle>}
 </g>
 })}
 <text x="50" y="210">{points[0].label.split(" · ")[0]}</text>
 <text textAnchor="end" x="670" y="210">{points.at(-1)!.label.split(" · ")[0]}</text>
 </svg>
 <label>Visible range start<input type="range" min="0" max="99" value={range[0]} onChange={e=>zoom([+e.target.value,100])}/></label>
 </>:source&&<p>No numeric points in range</p>}
 </>}
 </section>
}
