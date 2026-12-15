<script lang="ts">
 import {onMount,tick} from 'svelte'
 import {invoke,Channel} from '@tauri-apps/api/core'
 import {Terminal} from '@xterm/xterm'
 import {FitAddon} from '@xterm/addon-fit'
 import '@xterm/xterm/css/xterm.css'


 let root:HTMLDivElement
 let term:Terminal
 const fit=new FitAddon()
 export let state:'off'|'starting'|'live'|'closed'|'stopping'='off'
 let error='',session=0
 let pending=Promise.resolve()
 $: waiting=state==='starting'||state==='stopping'

 function resize(){
   if(!root.clientWidth||!root.clientHeight)return
   fit.fit()
   if(state==='live')void invoke('linux_resize',{cols:term.cols,rows:term.rows}).catch(e=>{error=String(e)})
 }
 onMount(()=>{
   term=new Terminal({fontSize:14,fontFamily:'Menlo, monospace',cursorBlink:true,scrollback:5000,
     theme:{background:'#1c1e24',foreground:'#e5e6eb',cursor:'#ff8753',selectionBackground:'#485365'}})
   term.attachCustomKeyEventHandler(e=>!(e.ctrlKey&&e.code==='Backquote'))
   term.loadAddon(fit)
   term.open(root)
   term.onData(data=>{
     const id=session
     pending=pending.then(async()=>{
       if(id===session&&state==='live')await invoke('linux_input',{data})
     }).catch(e=>{error=String(e)})
   })
   const observer=new ResizeObserver(resize)
   observer.observe(root)
   return ()=>{observer.disconnect();term.dispose()}
 })
 export async function start(){
   if(state==='live'){resize();term.focus();return}
   if(waiting)return
   const id=++session
   error='';state='starting'
   term.reset()
   await tick()
   resize()
   const events=new Channel<number[]>()
   events.onmessage=bytes=>{
     if(id!==session)return
     if(bytes.length)term.write(Uint8Array.from(bytes))
     else if(state!=='stopping'){state='closed';session++}
   }
   try{
     await invoke('linux_open',{cols:term.cols,rows:term.rows,events})
     if(id!==session)return
     state='live'
     await tick()
     resize();if(root.clientWidth&&!document.querySelector('dialog[open]'))term.focus()
   }catch(e){state='off';error=String(e)}
 }
 export async function stop(erase=false){
   error='';state='stopping'
   try{
     await invoke('linux_stop',{reset:erase})

     session++;state='off';term.reset()
     return true
   }catch(e){state='closed';error=String(e);return false}
 }
</script>

{#if error}<div class="warning" role="alert">{error}</div>{/if}
<div class="screen">
 <div class="pty" class:visible={state==='live'||state==='closed'} bind:this={root}></div>
 {#if state==='closed'}
 <button class="resume" on:click={start}>Reconnect terminal</button>
 {:else if state!=='live'}
 <div class="intro">
 {#if state==='off'}<button on:click={start}>Start Debian</button>
 {:else if state==='starting'}Starting Debian…
 {:else}Shutting down Debian…{/if}
 </div>
 {/if}
</div>
<style>
 .screen{flex:1;min-height:0;position:relative;display:grid;place-items:center;overflow:auto}
 .pty{position:absolute;inset:10px 4px 6px 12px;visibility:hidden}
 .visible{visibility:visible}
 .intro{color:var(--silver);font:13px var(--mono)}
 button,.resume{background:#215d93;color:white;border-radius:4px;padding:7px 12px}
 .resume{position:absolute;bottom:15px}
 .warning{background:#422f29;color:#ffc49c;padding:8px;overflow-wrap:anywhere;white-space:pre-wrap;max-height:90px;overflow:auto}
</style>
