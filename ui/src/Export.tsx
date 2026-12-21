import {useEffect,useRef,useState} from "react"
import {call} from "./api"
import type {Page} from "./Grid"
export function Export({page,keys}:{page:Page;keys:string[]}){
 const dialog=useRef<HTMLDialogElement>(null)
 const [format,change]=useState("Json")
 const [selected,select]=useState<number[]>([])
 const [safe,protect]=useState(true)
 const [overwrite,replace]=useState(false)
 const [busy,lock]=useState(false)
 const [status,tell]=useState("")
 useEffect(()=>{select([]);replace(false)},[page])
 async function save(){
  lock(true);tell("Writing locally…")
  try{
   await call("export",{job:{page,keys,selected,format,safe,overwrite}})
   tell("Export saved");dialog.current?.close()
  }catch(e){tell(String(e))}finally{lock(false);replace(false)}
 }
 return <>
 <button onClick={()=>{tell("");dialog.current?.showModal()}}>Export</button>
 <output>{status}</output>
 <dialog ref={dialog} onCancel={e=>{if(busy)e.preventDefault()}}>
 <h2>Export locally</h2>
 <label>Format<select value={format} onChange={e=>change(e.target.value)}><option value="Json">Typed JSON v1</option><option value="Csv">CSV</option></select></label>
 <p>CSV drops types, keys, attributes and exact binary representations. Typed JSON includes raw bytes.</p>
 {format==="Csv"&&<label><input type="checkbox" checked={safe} onChange={e=>protect(e.target.checked)}/> Prefix text starting with =, +, − or @ with an apostrophe, including negative numbers.</label>}
 <label>Select rows to export, or leave empty for the entire current page
 <select multiple aria-label="Selected rows" value={selected.map(String)} onChange={e=>select([...e.target.selectedOptions].map(o=>+o.value))}>
 {Array.from({length:page.rows},(_,i)=><option key={i} value={i}>{i+1} · {page.columns[0].cells[i].text}</option>)}</select></label>
 <label><input type="checkbox" checked={overwrite} onChange={e=>replace(e.target.checked)}/> Allow replacing an existing file</label>
 <output>{status}</output>
 <div className="actions"><button disabled={busy} onClick={()=>dialog.current?.close()}>Cancel</button><button className="primary" disabled={busy} onClick={save}>Choose file</button></div>
 </dialog></>
}
