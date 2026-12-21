import {useRef,useState} from "react"
import {call,Tab,Target} from "./api"
import {Cell,Series,types} from "./Grid"

type ResultView={received:number;elapsed_ms:number;engine_ms:number|null;kind:string;tag:number;cells:Cell[];columns:Series[];detail:unknown}
function Syntax({text}:{text:string}){
 const pattern=/(\x60[\w.]*|"(?:\\.|[^"\\])*"|(?:^|\s)\/[^\n]*|\d{4}\.\d\d\.\d\d(?:D[\d:.]+)?|\b(?:select|from|exec|update|delete|by|where|sum|count|avg)\b|[{}])/gm
 return <pre className="syntax" aria-label="Syntax preview">{text.split(pattern).map((token,i)=>{
 if(i%2===0)return token
 const type=token.startsWith("`")?"symbol":token.startsWith('"')?"string":token.trimStart().startsWith("/")?"comment":/^\d/.test(token)?"time":/[{}]/.test(token)?"lambda":"keyword"
 return <span key={i} className={type}>{token}</span>
 })}</pre>
}
function Viewer({result}:{result:ResultView}){
 const [offset,move]=useState(0)
 const rows=result.columns[0]?.cells.length??result.cells.length
 return <>
 <h3>{result.kind} · {types[Math.abs(result.tag)]??result.tag}</h3>
 {result.columns.length>0?<div className="scroll"><table><thead><tr>{result.columns.map((c,i)=><th key={i}>{c.name}<small>{types[c.tag]}</small></th>)}</tr></thead>
 <tbody>{Array.from({length:Math.min(100,rows-offset)},(_,i)=><tr key={i}>{result.columns.map((c,k)=><td key={k}>{c.cells[i+offset].text}</td>)}</tr>)}</tbody></table></div>:
 result.detail?<pre>{JSON.stringify(result.detail,null,2)}</pre>:<div className="values">{result.cells.slice(offset,offset+100).map((c,i)=><code key={i} title={c.raw}>{c.text}</code>)}</div>}
 {rows>100&&<div className="actions"><button disabled={!offset} onClick={()=>move(offset-100)}>Previous</button><button disabled={offset+100>=rows} onClick={()=>move(offset+100)}>Next</button></div>}
 </>
}
export function Editor({parent,initial,close}:{parent:Tab;initial:string;close:()=>void}){
 const [target,enable]=useState<Target>()
 const [value,set]=useState(initial)
 const [confirm,sign]=useState("")
 const [busy,lock]=useState(false)
 const [error,warn]=useState("")
 const [result,display]=useState<ResultView>()
 const [completions,suggest]=useState<string[]>([])
 const [table,forTable]=useState(initial.match(/\bfrom\s+([.a-zA-Z0-9_]+)/)?.[1]??"")
 const [logging,log]=useState(false)
 const [script,rename]=useState("")
 const [saved,list]=useState<[string,string][]>([])
 const [namespace,scope]=useState(".")
 const generation=useRef(0)
 const [help,toggle]=useState(false)
 const source=useRef<HTMLTextAreaElement>(null)
 const credential=useRef<HTMLInputElement>(null)
 const {host,port,environment}=parent.profile
 const production=environment==="Production"
 async function connect(){
  lock(true);warn("")
  try{
   enable(await call<Target>("open_editor",{id:parent.id,confirmation:production?confirm:"execute",secret:credential.current?.value}))
  }catch(e){warn(String(e))}finally{lock(false)}
 }
 async function run(selection:boolean){
  if(!target||busy||!source.current)return
  const area=source.current
  const query=selection?value.slice(area.selectionStart,area.selectionEnd):value
  if(!query.trim()){warn("Choose q source to run");return}
  lock(true);warn("")
  const rev=++generation.current
  if(logging)void call("record",{query}).catch(e=>warn(String(e)))
  try{
   const next=await call<ResultView>("evaluate",{id:target.id,query})
   if(rev===generation.current)display(next)
  }catch(e){
   if(rev===generation.current){
    warn(String(e))
    if(/unknown|Disconnected|Limit reached/.test(String(e))){
     void call("disconnect",{id:target.id});enable(undefined);sign("")
    }
   }
  }finally{if(rev===generation.current)lock(false)}
 }
 function stop(){
  generation.current++;lock(false);warn("Stopped waiting · Server outcome unknown")
  if(target)void call("disconnect",{id:target.id})
  enable(undefined);sign("")
 }
 async function complete(){
  suggest([])
  try{
   const fields=await call<{name:string}[]>("describe",{id:parent.id,name:table})
   suggest(fields.map(x=>x.name))
  }catch(e){warn(String(e))}
 }
 function insert(text:string){
  const area=source.current!
  set(value.slice(0,area.selectionStart)+text+value.slice(area.selectionEnd));suggest([]);area.focus()
 }
 return <section className="pane editor">
 <div className="actions">
 <strong>{environment} · {host}:{port}</strong>
 <small>{target?"Execution session "+target.id:"Execution disabled"}</small>
 <button onClick={()=>{if(target)void call("disconnect",{id:target.id});close()}}>Close query</button></div>
 <p>Unrestricted q can change shared globals. Each editor uses a separate session.</p>
 {!target&&<div className="actions">
 {production&&<label>Confirm {host}:{port}<input value={confirm} onChange={e=>sign(e.target.value)}/></label>}
 <label>Session credential<input type="password" autoComplete="off" ref={credential}/></label>
 <button disabled={busy||(production&&confirm!==host+":"+port)} onClick={connect}>Enable execution</button></div>}
 <textarea ref={source} spellCheck={false} aria-label="q source" value={value}
 onChange={e=>set(e.target.value)} onKeyDown={e=>{
 if(e.key==="Enter"&&(e.metaKey||e.ctrlKey)){e.preventDefault();run(e.currentTarget.selectionStart!==e.currentTarget.selectionEnd)}
 }}/>
 <Syntax text={value}/>
 <details><summary>Namespace and scripts</summary>
 <p>Some peers reset scope after each message. Insert scope into the buffer and run it with the query.</p>
 <div className="actions"><input aria-label="Namespace" value={namespace} onChange={e=>scope(e.target.value)}/>
 <button disabled={!/^\.(?:[A-Za-z][A-Za-z0-9_]*)?$/.test(namespace)} onClick={()=>set('system "d '+namespace+'";'+value)}>Insert namespace</button></div>
 <div className="actions"><input aria-label="Script name" placeholder="Script name" value={script} onChange={e=>rename(e.target.value)}/>
 <button disabled={!script.trim()} onClick={()=>call("save_script",{name:script,query:value}).then(()=>warn("Script saved")).catch(e=>warn(String(e)))}>Save script</button>
 <button onClick={()=>call<[string,string][]>("scripts").then(list).catch(e=>warn(String(e)))}>Saved scripts</button></div>
 <div className="actions"><label><input type="checkbox" checked={logging} onChange={e=>log(e.target.checked)}/> Keep local history for this tab</label>
 <button onClick={()=>call<string[]>("history").then(qs=>list(qs.map(q=>[q.slice(0,60),q]))).catch(e=>warn(String(e)))}>View history</button>
 <button onClick={()=>call("clear_history").then(()=>list([])).catch(e=>warn(String(e)))}>Clear history</button></div>
 {saved.map(([name,q],i)=><button key={i} onClick={()=>set(q)}>{name}</button>)}
 </details>
 <div className="actions">
 <button className="primary" disabled={!target||busy} onClick={()=>run(false)}>Run buffer</button>
 <button disabled={!target||busy} onClick={()=>run(true)}>Run selection</button>
 {target&&busy&&<button onClick={stop}>Stop waiting</button>}
 <button onClick={()=>toggle(!help)}>q help</button></div>
 {help&&<p>select columns from table where conditions · Use exec for a scalar or vector. Prefix symbols with a backtick.</p>}
 <div className="actions filters"><input aria-label="Completion table" placeholder="Qualified table" value={table} onChange={e=>{forTable(e.target.value);suggest([])}}/>
 <button disabled={!table} onClick={complete}>Complete</button>
 {completions.map(name=><button key={name} onClick={()=>insert(name)}>{name}</button>)}</div>
 <output>{busy?"Working…":error}</output>
 {result&&<>{error&&<strong>Stale result</strong>}<small>Client {result.elapsed_ms.toFixed(2)} ms · Engine {result.engine_ms===null?"unavailable":result.engine_ms+" ms"} · {result.received} bytes received</small>
 <Viewer key={generation.current} result={result}/></>}
 </section>
}
