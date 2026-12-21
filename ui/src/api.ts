export type Profile = {name:string;environment:string;host:string;port:number;tls:boolean}
export type Target = {id:string;capability:number}
export type Tab = Target & {profile:Profile;connected:boolean}
declare global {
  interface Window { __TAURI__: { core: { invoke<T>(command:string,args?:Record<string,unknown>):Promise<T> } } }
}
export function call<T>(command:string,args?:Record<string,unknown>):Promise<T>{
  return window.__TAURI__.core.invoke<T>(command,args)
}
