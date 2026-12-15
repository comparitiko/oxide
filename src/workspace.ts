import {invoke} from '@tauri-apps/api/core'

export function guest<T=void>(op:string,path:string,options:Record<string,unknown>={}){
  return invoke<T>('linux_files',{req:{op,path,...options}})
}
export const parent=(path:string)=>path.split('/').slice(0,-1).join('/')
export const join=(folder:string,name:string)=>folder?folder+'/'+name:name

export type FileTarget={path:string,directory:boolean}
export type FileClip={items:FileTarget[],mode:'cut'|'copy'}
export type BatchResult={done:{source:string,target:string}[],error?:string}

export function selectPaths(visible:string[],previous:Set<string>,anchor:string,path:string,add:boolean,range:boolean){
  if(!path)return new Set<string>()
  const first=visible.indexOf(anchor),last=visible.indexOf(path)
  if(range&&first>=0&&last>=0){
    const slice=visible.slice(Math.min(first,last),Math.max(first,last)+1)
    return new Set(add?[...previous,...slice]:slice)
  }
  const next=add?new Set(previous):new Set<string>()
  if(next.has(path))next.delete(path)
  else next.add(path)
  return next
}

// An included directory already carries its children through a group operation.
export function topLevel(items:FileTarget[]){
  const dirs=new Set(items.filter(i=>i.directory).map(i=>i.path))
  return items.filter(({path})=>{
    for(let p=parent(path);p;p=parent(p))if(dirs.has(p))return false
    return !!path
  })
}

export function pasteFolder(clip:FileClip|null,target:FileTarget){
  if(!clip?.items.length)return null
  const folder=target.directory?target.path:parent(target.path)
  if(clip.items.some(({path})=>!path||folder===path||folder.startsWith(path+'/')))return null
  if(clip.mode==='cut'&&clip.items.every(({path})=>parent(path)===folder))return null
  return folder
}

export function remapClip(clip:FileClip|null,from:string,to:string){
  if(!clip)return null
  const items=clip.items.flatMap(item=>{
    if(item.path!==from&&!item.path.startsWith(from+'/'))return [item]
    return to?[{...item,path:to+item.path.slice(from.length)}]:[]
  })
  return items.length?{...clip,items}:null
}
