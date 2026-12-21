import {Editor} from "./Editor"
import {Explorer} from "./Explorer"
import {useEffect,useRef,useState} from "react"
import {createRoot} from "react-dom/client"
import {call,Profile,Target,Tab} from "./api"
import "./style.css"

const local:Profile={name:"Local",host:"127.0.0.1",port:5000,tls:false,environment:"Development"}
const endpoint=(p:Profile)=>p.host+":"+p.port

type Saved={id:string;profile:Profile;remember:boolean}
function App(){
 const [profile,set]=useState(local)
 const [tabs,update]=useState<Tab[]>([])
 const [id,select]=useState("")
 const [busy,lock]=useState(false)
 const [status,tell]=useState("")
 const [editors,create]=useState<{key:number;parent:Tab;initial:string}[]>([])
 const next=useRef(0)
 const [active,focus]=useState(0)
 const current=tabs.find(t=>t.id===id)
 const [records,list]=useState<Saved[]>([])
 const [key,choose]=useState("")
 const [remember,keep]=useState(false)
 const credential=useRef<HTMLInputElement>(null)
 const selected=records.find(r=>r.id===key)
 function load(record?:Saved){
   choose(record?.id??"")
   set(record?.profile??local)
   keep(record?.remember??false)
   if(credential.current)credential.current.value=""
   tell("")
 }
 async function refresh(){list(await call<Saved[]>("profiles"))}
 useEffect(()=>{refresh().catch(e=>tell(String(e)))},[])
 async function save(){
   lock(true)
   try{
     const updated=await call<Saved>("save_profile",{profile,id:key||null,secret:remember?credential.current?.value:null})
     await refresh()
     load(updated)
     tell("Profile saved")
   }catch(e){tell(String(e))}finally{lock(false)}
 }
 async function remove(){
   try{await call("delete_profile",{id:key});load();await refresh()}catch(e){tell(String(e))}
 }
 function openQ(initial:string){
  if(!current)return
  const key=++next.current
  create(all=>[...all,{key,parent:current,initial}]);focus(key)
 }
 async function open(test:boolean){
   if(busy)return
   lock(true)
   const secret=credential.current?.value
   const auth={profile,saved:!secret&&selected?.remember&&remember?key:null,secret:secret||null}
   tell(test?"Testing connection…":"Connecting…")
   try{
     if(test){
       const level=await call<number>("test_connection",auth)
       tell("Test succeeded · IPC "+level+" · Closed")
     }else{
       const t=await call<Target>("connect",auth)
       update(ts=>[...ts,{...t,profile,connected:true}])
       select(t.id)
       if(credential.current)credential.current.value=""
       tell("")
     }
   }catch(e){tell(String(e))}finally{lock(false)}
 }
 async function close(){
   await call("disconnect",{id})
   create(all=>all.filter(t=>t.parent.id!==id));focus(0)
   update(ts=>ts.map(t=>t.id===id?{...t,connected:false}:t))
 }
 return <>
 <header><span className="brand">K</span><strong>KrustDB <span>Studio</span></strong><small>Workspace</small></header>
 <div className="shell">
 <aside>
 <h2>Connections</h2>
 {tabs.map(t=><button key={t.id} className="connection" aria-pressed={t.id===id} onClick={()=>select(t.id)}>
 <b>{t.profile.name} · {t.profile.environment}</b><small>{endpoint(t.profile)} · {t.connected?"Connected":"Disconnected"}</small></button>)}
 <form onSubmit={e=>{e.preventDefault();void open(false)}}>
 <label>Saved profiles<select aria-label="Saved profiles" value={key} onChange={e=>load(records.find(x=>x.id===e.target.value))}>
 <option value="">New connection</option>{records.map(x=><option key={x.id} value={x.id}>{x.profile.name} · {endpoint(x.profile)}</option>)}</select></label>
 <fieldset disabled={busy}>
 <label>Name<input required value={profile.name} onChange={e=>set({...profile,name:e.target.value})}/></label>
 <div className="address">
 <label>Host<input required value={profile.host} onChange={e=>set({...profile,host:e.target.value})}/></label>
 <label>Port<input type="number" min={1} max={65535} required value={profile.port||""} onChange={e=>set({...profile,port:+e.target.value})}/></label></div>
 <label>Environment<select value={profile.environment} onChange={e=>set({...profile,environment:e.target.value})}>
 {["Development","Staging","Production"].map(s=><option key={s}>{s}</option>)}</select></label>
 <label><input type="checkbox" checked={profile.tls} onChange={e=>set({...profile,tls:e.target.checked})}/> Verified TLS</label>
 <label>Credential<input type="password" autoComplete="off" ref={credential} placeholder={selected?.remember&&remember?"Saved in OS store":"user:password (optional)"}/></label>
 <label><input type="checkbox" checked={remember} onChange={e=>keep(e.target.checked)}/> Remember in OS store on save</label>
 <div className="actions"><button type="button" onClick={save}>Save profile</button>
 {selected&&<><button type="button" onClick={()=>{load();set({...profile,name:profile.name+" copy"})}}>Duplicate</button>
 <button type="button" onClick={remove}>Delete</button></>}</div>
 <div className="actions"><button type="button" onClick={()=>open(true)}>Test connection</button><button className="primary">Connect</button></div>
 </fieldset><output>{status}</output>
 </form></aside>
 <main>{current?<>
 <div className="target"><div><strong>{current.profile.name} · {current.profile.environment}</strong>
 <small>{endpoint(current.profile)} · Session {id} · IPC {current.capability}</small></div>
 <span role="status">{current.connected?"Connected":"Disconnected"}</span>
 {current.connected&&<button onClick={close}>Disconnect</button>}</div>
 <div className="notice">
 <button onClick={()=>focus(0)}>Browse · Client-side restriction only</button>
 {editors.filter(t=>t.parent.id===id).map(t=><button key={t.key} aria-pressed={t.key===active} onClick={()=>focus(t.key)}>Query {t.key}</button>)}
 {current.connected&&<button onClick={()=>openQ("")}>+ New query</button>}
 </div>
 {current.connected&&<div hidden={editors.some(t=>t.parent.id===id&&t.key===active)}><Explorer key={current.id} id={current.id} openQ={openQ}/></div>}
 {editors.map(t=><div key={t.key} hidden={id!==t.parent.id||t.key!==active}><Editor parent={t.parent} initial={t.initial} close={()=>{create(all=>all.filter(x=>x.key!==t.key));focus(0)}}/></div>)}
 </>:<section className="empty">
 <svg viewBox="0 0 96 96" width="100" aria-hidden="true" fill="none" stroke="currentColor" strokeWidth="2"><path d="M15 30v36q33 28 66 0V30M15 48q33 28 66 0"/><ellipse cx="48" cy="30" rx="33" ry="13"/><path d="M34 30h28m-14-6v12"/></svg>
 <h1>Connect to a database</h1><p>Choose an endpoint to explore tables and schemas.<br/>New sessions start in browse mode.</p></section>}
 </main></div></>
}
createRoot(document.getElementById("root")!).render(<App/>)
