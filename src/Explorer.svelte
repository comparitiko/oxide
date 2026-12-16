<script lang="ts">
 import {onMount,tick} from 'svelte'
 import {ChevronRight,ChevronDown,Folder,FolderOpen,File,FileCode2,RefreshCw,Pencil,Trash2,FolderPlus,FilePlus2} from 'lucide-svelte'
 import {guest,join,parent,pasteFolder,selectPaths,topLevel,type FileClip,type FileTarget} from './workspace'
 export let active:string
 export let clip:FileClip|null
 export let fileMenu:(event:MouseEvent,path:string,directory?:boolean)=>void
 export let askDelete:(items:FileTarget[])=>void
 export let transfer:(item:FileClip,folder:string)=>Promise<void>
 export let open:(path:string)=>Promise<void>
 export let changed:(from:string,to:string)=>void
 export let beforeChange:()=>Promise<boolean>
 export let disabled:boolean
 export let online:boolean
 export let reconnect:(()=>void)|undefined

 type Entry={name:string,directory:boolean}
 let tree:Record<string,Entry[]>={},expanded=new Set(['']),selected=''
 let chosen=new Set<string>(),anchor=''
 function rowItem(row:HTMLButtonElement){
   return {path:row.dataset.entry!,directory:row.dataset.directory==='true'}
 }
 function visible(){
   return entries().slice(1).map(rowItem)
 }
 function choose(path:string,add=false,range=false){
   const order=range?visible().map(item=>item.path):[]
   if(!range||!order.includes(anchor))anchor=path
   chosen=selectPaths(order,chosen,anchor,path,add,range)
 }
 export function group(item:FileTarget){
   if(!item.path)return []
   return chosen.has(item.path)?keyboardGroup():[item]
 }
 export function keyboardGroup(){
   return topLevel(visible().filter(row=>chosen.has(row.path)))
 }
 function menuFor(e:MouseEvent,path:string,directory:boolean){
   if(!chosen.has(path))choose(path)
   fileMenu(e,path,directory)
 }
 export function clearSelection(){choose('')}
 export function selectAll(){chosen=new Set(visible().map(i=>i.path));anchor=[...chosen][0]??''}
 export async function showResults(folder:string,items:string[]){
   chosen=new Set(items);anchor=items[0]??''
   selected=folder
   for(const dir of [folder,...items.map(parent)]){
     for(let p=dir;p;p=parent(p))expanded.add(p)
   }
   expanded=new Set(expanded.add(''))
   await refresh()
   await tick()
 }
 export function focusFolder(folder:string){
   if(root?.isConnected)(entries().find(row=>row.dataset.entry===folder)??root).focus()
 }
 let action='',source='',name='',error='',loading=false,working=false
 export function editing(){return working||!!action||!!drag}
 let field:HTMLInputElement
 let request=0
 export async function refresh(){
   if(!online||working)return
   const id=++request
   loading=true
   try{
     const next:Record<string,Entry[]>={}
     const visit=async(folder:string)=>{
       const rows=await guest<Entry[]>('list',folder)
       next[folder]=rows
       for(const row of rows){
         const path=join(folder,row.name)
         if(row.directory&&expanded.has(path))await visit(path)
       }
     }
     await visit('')
     if(id===request){
       tree=next;error=''
       const present=new Set(Object.entries(next).flatMap(([dir,rows])=>rows.map(row=>join(dir,row.name))))
       chosen=new Set([...chosen].filter(path=>present.has(path)))
     }
   }catch(e){if(id===request)error=String(e)}finally{if(id===request)loading=false}
 }
 function reveal(path:string){
   selected=parent(path)
   for(let p=selected;p;p=parent(p))expanded.add(p)
   expanded=new Set(expanded.add(''))
   void refresh()
 }
 $: if(online)reveal(active)
 onMount(()=>{
   const timer=setInterval(()=>{if(!drag&&!action&&!loading&&!document.hidden)void refresh()},3500)
   return ()=>{cancelDrag();request++;clearInterval(timer)}
 })
 function toggle(path:string){
   if(expanded.has(path)){expanded.delete(path);selected=parent(path)}
   else {expanded.add(path);selected=path}
   expanded=new Set(expanded)
   void refresh()
 }
 export function remap(from:string,to:string){
   const affected=(path:string)=>path===from||path.startsWith(from+'/')
   const update=(path:string)=>affected(path)?to+path.slice(from.length):path
   expanded=new Set([...expanded].filter(path=>to||!affected(path)).map(update))
   selected=!to&&affected(selected)?parent(from):update(selected)
   chosen=new Set([...chosen].filter(path=>to||!affected(path)).map(update))
   anchor=!to&&affected(anchor)?'':update(anchor)
 }
 // Pointer capture keeps Linux paths inside the explorer, including on macOS
 // where the webview also handles native Finder drops.
 type Drag={path:string,item:FileClip,id:number,button:HTMLButtonElement,x:number,y:number}
 let drag:Drag|undefined,dragging=false,dropFolder:string|undefined
 let root:HTMLButtonElement,frame=0,expandTimer:ReturnType<typeof setTimeout>
 let pointerX=0,pointerY=0,suppressClick=false
 function preview(node:HTMLElement){
   document.body.appendChild(node)
   return {destroy:()=>node.remove()}
 }
 function startDrag(e:PointerEvent,path:string,directory:boolean){
   if(e.button!==0||e.ctrlKey||!e.isPrimary||disabled||working||action||!online)return
   const button=e.currentTarget as HTMLButtonElement
   button.setPointerCapture(e.pointerId)
   drag={path,item:{mode:'cut',items:group({path,directory})},id:e.pointerId,button,x:e.clientX,y:e.clientY}
 }
 function folderAt(x:number,y:number){
   const element=document.elementFromPoint(x,y)?.closest<HTMLElement>('[data-folder]')
   return element&&root.parentElement?.contains(element)?element.dataset.folder:undefined
 }
 function trackDrop(){
   if(!drag||!dragging)return
   const sidebar=root.parentElement!
   const bounds=sidebar.getBoundingClientRect()
   if(pointerX>=bounds.left&&pointerX<=bounds.right&&pointerY>=bounds.top&&pointerY<=bounds.bottom){
     if(pointerY<bounds.top+28)sidebar.scrollTop-=6
     else if(pointerY>bounds.bottom-28)sidebar.scrollTop+=6
   }
   const folder=folderAt(pointerX,pointerY)
   const next=folder===undefined?undefined:pasteFolder(drag.item,{path:folder,directory:true})??undefined
   if(next!==dropFolder){
     clearTimeout(expandTimer)
     dropFolder=next
     if(next!==undefined&&!expanded.has(next)){
       expandTimer=setTimeout(()=>{if(!expanded.has(next))toggle(next)},600)
     }
   }
   frame=requestAnimationFrame(trackDrop)
 }
 function movePointer(e:PointerEvent){
   if(!drag||drag.id!==e.pointerId)return
   pointerX=e.clientX;pointerY=e.clientY
   if(dragging||Math.hypot(pointerX-drag.x,pointerY-drag.y)<5)return
   dragging=true
   error=''
   trackDrop()
 }
 function cancelDrag(){
   if(!drag)return
   const {button,id}=drag
   drag=undefined
   if(dragging){
     suppressClick=true
     setTimeout(()=>suppressClick=false,0)
   }
   dragging=false;dropFolder=undefined
   clearTimeout(expandTimer)
   cancelAnimationFrame(frame)
   if(button.hasPointerCapture(id))button.releasePointerCapture(id)
 }
 async function drop(e:PointerEvent){
   if(!drag||drag.id!==e.pointerId)return
   const item=drag.item,folder=folderAt(e.clientX,e.clientY)
   const to=dragging&&folder!==undefined?pasteFolder(item,{path:folder,directory:true}):null
   cancelDrag()
   if(to===null||disabled||working||action||!online)return
   await transfer(item,to)
 }
 $: if(disabled||!online)cancelDrag()
 let folder:string|undefined
 export async function begin(op:string,path?:string,fullPath=false,directory=false){
   if(working||disabled)return
   action=op;source=path??'';error=''
   folder=fullPath?undefined:op==='rename'?parent(source):path
   name=fullPath?source:op==='rename'?source.slice(source.lastIndexOf('/')+1):folder===undefined&&selected?selected+'/':''
   await tick()
   if(!field||!op)return
   field.focus()
   if(op==='rename'){
     const dot=name.lastIndexOf('.')
     const start=name.lastIndexOf('/')+1
     field.setSelectionRange(start,!directory&&dot>start?dot:name.length)
   }
 }
 async function apply(){
   if(working||disabled)return
   if(folder!==undefined&&(!name.trim()||name.includes('/')||name==='.'||name==='..')){
     error='Enter a single name without slashes.'
     return
   }
   const target=join(folder??'',name)
   if(action==='rename'&&source===target){void begin('');return}
   await commit(action,source,target)
 }
 function entries(){
   return Array.from(root.parentElement!.querySelectorAll<HTMLButtonElement>('[data-entry]'))
 }
 function navigate(e:KeyboardEvent){
   if(e.altKey||e.metaKey&&['ArrowLeft','ArrowRight'].includes(e.key))return
   if(!['ArrowDown','ArrowUp','ArrowLeft','ArrowRight'].includes(e.key))return
   e.preventDefault()
   const rows=entries()
   const index=rows.indexOf(e.currentTarget as HTMLButtonElement)
   const {path,directory}=rowItem(rows[index])
   let next:HTMLButtonElement|undefined
   if(e.key==='ArrowLeft'){
     if(directory&&expanded.has(path)){toggle(path);return}
     if(path)next=rows.find(row=>row.dataset.entry===parent(path))
   }else if(e.key==='ArrowRight'){
     if(!directory)return
     if(!expanded.has(path)){toggle(path);return}
     const child=rows[index+1]
     if(child&&parent(child.dataset.entry!)===path)next=child
   }else next=rows[index+(e.key==='ArrowDown'?1:-1)]
   if(next){
     if(e.shiftKey&&!anchor)anchor=rows[index].dataset.entry!
     choose(next.dataset.entry!,e.metaKey,e.shiftKey)
     next.focus()
   }
 }
 async function pick(e:MouseEvent,path:string,directory:boolean){
   if(suppressClick&&e.detail)return
   const row=e.currentTarget as HTMLButtonElement
   row.focus()
   choose(path,e.metaKey||e.ctrlKey,e.shiftKey)
   if(e.metaKey||e.ctrlKey||e.shiftKey)return
   if(directory)toggle(path)
   else{
     await open(path)
     await tick()
     if(e.detail<2&&row.isConnected)row.focus({preventScroll:true})
   }
 }
 async function commit(op:string,from:string,target:string){
   working=true
   try{
     if(!await beforeChange())return
     if(op==='write')await guest('write',target,{text:''})
     if(op==='mkdir')await guest('mkdir',target)
     if(op==='rename'){
       await guest(op,from,{dest:target})
       changed(from,target)
     }
     if(op==='write')await open(target)
     selected=parent(target)
     for(let p=selected;p;p=parent(p))expanded.add(p)
     expanded=new Set(expanded.add(''))
     action='';error=''
   }catch(e){
     error=String(e)
     if(!action){await tick();root?.scrollIntoView({block:'nearest'})}
     return
   }finally{working=false}
   await refresh()
   await tick()
   if(root?.isConnected){
     chosen=new Set([target]);anchor=target
     focusFolder(target)
   }
   return target
 }
</script>

<svelte:window on:blur={cancelDrag} on:keydown={e=>{if(e.key==='Escape')cancelDrag()}}/>
{#if dragging&&drag}
 <div use:preview class="preview" aria-hidden="true" style:left={pointerX+12+'px'} style:top={pointerY+12+'px'}>
   {drag.item.items.length>1?drag.item.items.length+' items':drag.path.slice(drag.path.lastIndexOf('/')+1)}
 </div>
{/if}
<div class="tools bar">
 <strong>Files{chosen.size>1?' · '+chosen.size:''}</strong><div class="grow"></div>
 <button disabled={!online||disabled||working} on:click={()=>begin('write')} title="New file"><FilePlus2/></button>
 <button disabled={!online||disabled||working} on:click={()=>begin('mkdir')} title="New folder"><FolderPlus/></button>
 <button disabled={!online||loading} on:click={()=>refresh()} title="Refresh"><RefreshCw/></button>
</div>
<button class="root" bind:this={root} data-folder="" data-entry="" data-directory="true" on:keydown={navigate} class:target={dropFolder===''} disabled={!online||disabled||working||!!action} on:contextmenu={e=>menuFor(e,'',true)} aria-expanded={expanded.has('')} on:click={()=>{root.focus();clearSelection();toggle('')}}>
 {#if expanded.has('')}<ChevronDown/>{:else}<ChevronRight/>{/if}Workspace
</button>
{#if action}
 <form on:submit|preventDefault={apply}>
 <label>{action==='rename'?'Rename':action==='mkdir'?'New folder':'New file'}{#if folder!==undefined}<small>~/workspace/{folder}{folder?'/':''}</small>{/if}<input disabled={working} on:keydown={e=>{if(e.key==='Escape')void begin('')}} required bind:this={field} bind:value={name} placeholder={action==='write'&&folder===undefined?'src/main.rs':'Name'}/></label>
 <button class="primary" disabled={working||disabled}>{action==='rename'?'Rename':'Create'}</button>
 <button type="button" disabled={working} on:click={()=>begin('')}>Cancel</button>
 </form>
{/if}
{#if error&&online}
 {#if reconnect&&/connection reset|connection refused|kex_exchange|broken pipe/i.test(error)}
  <p role="alert" title={error}>Lost connection to Debian.<br/><button class="primary" on:click={reconnect}>Reconnect</button></p>
 {:else}<p role="alert">{error}</p>{/if}
{/if}
{#snippet branch(folder:string,level:number)}
 {#each tree[folder]||[] as row (row.name)}
  {@const path=join(folder,row.name)}
  <div class="node" style:--guide={11+level*16+'px'}>
  <div class="entry" data-folder={row.directory?path:undefined} class:target={path===dropFolder}
    class:cut={clip?.mode==='cut'&&clip.items.some(item=>item.path===path)} class:dragging class:origin={dragging&&drag?.item.items.some(item=>item.path===path)} class:current={path===active} class:selected={chosen.has(path)}>
   <button class="pick" aria-expanded={row.directory?expanded.has(path):undefined} aria-pressed={chosen.has(path)} data-entry={path} data-directory={String(row.directory)} on:keydown={navigate} on:pointerdown={e=>startDrag(e,path,row.directory)} on:pointermove={movePointer}
     on:pointerup={drop} on:pointercancel={cancelDrag} on:lostpointercapture={cancelDrag}
     on:contextmenu={e=>menuFor(e,path,row.directory)} title={path} disabled={disabled||working||!!action} on:click={e=>pick(e,path,row.directory)}>
   {#if row.directory}
    {#if expanded.has(path)}<ChevronDown/>{:else}<ChevronRight/>{/if}
   {/if}
   <i class:folder={row.directory} class:rust={row.name.endsWith('.rs')} class:manifest={row.name==='Cargo.toml'} aria-hidden="true">
    {#if row.directory}
     {#if expanded.has(path)}<FolderOpen/>{:else}<Folder/>{/if}
    {:else if row.name.endsWith('.rs')||row.name.endsWith('.toml')}<FileCode2/>{:else}<File/>{/if}
   </i>
   <span>{row.name}</span></button>
   <div class="ops">
    <button disabled={disabled||working||!!action} title={'Rename '+row.name} on:click={()=>begin('rename',path,true,row.directory)}><Pencil/></button>
    <button disabled={disabled||working||!!action} title={'Delete '+row.name} on:click={()=>askDelete(group({path,directory:row.directory}))}><Trash2/></button>
   </div>
  </div>
  {#if row.directory&&expanded.has(path)}{@render branch(path,level+1)}{/if}
  </div>
 {/each}
{/snippet}
{#if !online}<p>Waiting for Linux…</p>
{:else if expanded.has('')}
 {@render branch('',0)}
 {#if !tree['']?.length&&!error}<p>{loading&&!tree['']?'Reading files…':'Empty workspace'}</p>{/if}
{/if}
<style>
 .tools{height:55px;padding:0 6px 0 12px;gap:0}
 strong,.root{font-size:12px}
 strong{font-weight:500;color:#bbbfc8}
 button{padding:4px;color:#c5c8cf;border-radius:4px;font-size:12px;gap:4px}
 button :global(svg){width:15px;height:15px}
 .root{width:100%;justify-content:flex-start;background:#ffffff06;border-radius:0;font-weight:650}
 .node{position:relative;min-width:calc(var(--guide) + 108px)}
 .node::before,.node::after{content:"";position:absolute;left:var(--guide);pointer-events:none;background:#50545d}
 .node::before{top:0;bottom:0;width:1px}
 .node:last-child::before{height:14px}
 .node::after{top:13px;width:8px;height:1px}
 .entry{display:flex;align-items:center;height:27px}
 .pick{padding-left:calc(var(--guide) + 10px);height:100%}
 .pick[data-directory=false]{padding-left:calc(var(--guide) + 26px)}
 .pick > :global(svg){width:13px;height:13px;color:#aab0bc;margin-right:-3px}
 .pick i{display:flex;color:#aab0bc}
 .pick .folder{color:#e6b778}
 .pick .rust{color:#ff986b}
 .pick .manifest{color:#89c6bd}
 .pick[aria-expanded=true]{color:#eeeef1}
 .tools{position:sticky;top:0;background:#1a1b1e;z-index:2}
 .entry:hover{background:#ffffff08}
 .entry.selected{background:#485164;color:white}
 .entry.selected .pick{color:white}
 .current{background:#573e33;color:white}
 .pick{min-width:0;flex:1;justify-content:flex-start;border-radius:0;gap:6px}
 .pick span{overflow:hidden;text-overflow:ellipsis}
 .ops{display:none}
 .entry:hover .ops,.entry:focus-within .ops{display:flex}
 .preview{position:fixed;z-index:60;pointer-events:none;max-width:230px;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;background:#303238;color:white;border:1px solid #67686e;border-radius:6px;padding:5px 9px;font-size:12px;box-shadow:0 3px 10px #0004}
 .entry.dragging .ops{display:none}
 .entry.origin,.entry.cut{opacity:.5}
 .pick:focus,.root:focus{outline:1px solid #ed9b73;outline-offset:-1px;background:#ed9b7315}
 .entry.origin .pick{cursor:grabbing}
 .entry.target,.root.target{background:#ff98552b;box-shadow:inset 0 0 0 1px #ed9b73;color:white}
 .target .pick{color:inherit}
 .ops :global(svg){width:13px;height:13px}
 p,form{padding:9px 11px;margin:0;font-size:12px;line-height:1.55;color:#a6adb9;overflow-wrap:anywhere}
 form{background:#25282e}
 form small{display:block;font:11px var(--mono);overflow-wrap:anywhere;margin-top:4px}
 input{width:100%;background:#15171b;border:1px solid #ed9b73;color:white;font:12px var(--mono);padding:5px;margin:5px 0}
 .primary{background:#954622;color:white}
 [role=alert]{color:#ffb093}
</style>
