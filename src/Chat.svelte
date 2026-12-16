<script lang="ts">
 import {copyText} from './copy.js'
 import {tick} from 'svelte'
 import {invoke} from '@tauri-apps/api/core'
 import {MessageCircleMore, ChevronDown, History, SquarePen, Maximize2, Minimize2, Minus, BookOpen, CodeXml, Eye, ArrowRight, ArrowUp, Settings2, X, Square, Copy, Search, Trash2, LoaderCircle, Check, RefreshCw, ArrowLeft} from 'lucide-svelte'
 import type {Draft,Page} from './model'
 import {chatModels,labelOf,sectionText,type ChatModel,type ChatContext,type ChatPreferences,type Turn,type Summary} from './chat'
 import Brand from './Brand.svelte'
 import './chat.css'
 export let page:Page
 export let d:Draft
 export let article:HTMLElement
 export let prefs:ChatPreferences
 export let onSettings:(v:ChatPreferences)=>void
 export let notify:(message:unknown)=>void
 export let navigate:(page:string)=>Promise<void>
 export let useSnippet:(text:string,replace:boolean)=>Promise<boolean>
 export let blocked:boolean

 let widget:HTMLElement,field:HTMLTextAreaElement,threadView:HTMLDivElement,modal:HTMLDialogElement
 let open=false,large=false,box='',modelMenu=false,loading=false
 let thread='',question='',quote='',diagnostic='',pending='',sending='',failure=''
 let pendingTask:Promise<void>|undefined
 let items:Turn[]=[],index:Summary[]=[],query='',remove:Summary|undefined
 let snapshot:ChatContext|undefined,past=false,proposed='',targetFile='',prior=''
 let suggestedLine=0,patched=''
 let model:ChatModel=prefs.model
 let key='',keyBusy=false,settingsError='',availability='',confirmRemove=false
 let selection='',sx=0,sy=0,serial=0,activePage=''
 const memory=new Map<string,{thread:string,question:string,quote:string,diagnostic:string}>()
 $: title=labelOf(page)
 $: text=sectionText(page)
 $: matches=index.filter(c=>(c.title+' '+c.question).toLowerCase().includes(query.trim().toLowerCase()))
 $: if(open&&page.id!==activePage)void activate(page.id)
 $: prompts=quote?['Explain this passage','How does it relate to my code?','Give me a hint']:
    diagnostic?['Explain this error','Give me a hint','How can I fix this?']:
    ['Explain this section',d.status==='Failed'&&!d.stale?'Why does my code fail?':'Walk me through my code','Compare my code with the example']

 function context():ChatContext{
   return {page:page.id,title,text,file:d.file,source:d.files[d.file]??'',selection:quote,diagnostic}
 }
 function remember(){
   if(activePage)memory.set(activePage,{thread,question,quote,diagnostic})
 }
 async function refresh(id:string){
   const turns=await invoke<Turn[]>('chat_messages',{thread:id})
   if(id!==thread)return
   items=turns
   await bottom()
 }
 async function activate(id:string,chosen?:string){
   const run=++serial
   remember()
   activePage=id
   const cached=memory.get(id)
   thread=chosen??cached?.thread??''
   question=chosen?'':cached?.question||''
   quote=chosen?'':cached?.quote||''
   diagnostic=chosen?'':cached?.diagnostic||''
   loading=true;items=[];failure='';selection=''
   try{
     if(!thread){
       const rows=await invoke<Summary[]>('chat_index')
       if(run!==serial)return
       thread=rows.find(row=>row.page===id)?.thread||crypto.getRandomValues(new Uint32Array(4)).join('-')
     }
     await refresh(thread)
   }catch(e){if(run===serial)failure=String(e)}
   finally{if(run===serial)loading=false}
 }
 function fresh(keepDialog=false){
   ++serial
   thread=crypto.getRandomValues(new Uint32Array(4)).join('-');items=[];quote='';diagnostic='';question='';failure='';loading=false
   if(!keepDialog){closeDialog();field?.focus()}
 }
 async function bottom(){await tick();if(threadView)threadView.scrollTop=threadView.scrollHeight}
 async function show(){
   open=true;modelMenu=false
   if(page.id!==activePage)await activate(page.id)
   await bottom();field?.focus()
 }
 function hide(){remember();open=false;modelMenu=false;moved=false}
 export async function askError(message:string){
   await show()
   diagnostic=message.slice(0,12000);quote=''
   question='What does this compiler error mean?'
   field?.focus()
 }
 function capture(){
   const selected=window.getSelection()
   if(!selected?.rangeCount||!article?.contains(selected.anchorNode)||!article.contains(selected.focusNode))return
   selection=selected.toString().trim().slice(0,6000)
   if(!selection)return
   const r=selected.getRangeAt(0).getBoundingClientRect()
   sx=Math.max(68,Math.min(innerWidth-68,r.x+r.width/2));sy=Math.max(102,r.y-5)
 }
 async function askSelection(){
   const value=selection
   selection='';window.getSelection()?.removeAllRanges()
   await show()
   quote=value;diagnostic=''
 }
 function dismiss(e:PointerEvent){
   const target=e.target as Element
   if(!target.closest('#ask-text'))selection=''
   if(!target.closest('.model-menu'))modelMenu=false
 }
 function escape(e:KeyboardEvent){
   if(e.key!=='Escape'||modal?.open)return
   if(modelMenu)modelMenu=false
   else if(selection)selection=''
   else if(open&&!document.querySelector('dialog[open]'))hide()
 }
 function dialog(name:string){
   modelMenu=false;box=name
   if(!modal.open)modal.showModal()
   modal.scrollTop=0
 }
 function closeDialog(){modal.close();box='';key='';settingsError='';confirmRemove=false}
 export function settings(){
   model=prefs.model;availability='';settingsError='';confirmRemove=false;key=''
   dialog('Chat settings')
 }
 async function saveSettings(){
   if(!model.trim()||keyBusy)return
   keyBusy=true;settingsError=''
   try{
     const updated=!!key.trim()
     if(updated)await invoke('set_chat_key',{key:key.trim()})
     key=''
     onSettings({model,hasKey:updated||prefs.hasKey})
     closeDialog()
     notify('Chat settings saved')
   }catch(e){settingsError=String(e)}finally{keyBusy=false}
 }
 async function forgetKey(){
   keyBusy=true;settingsError=''
   try{
     await invoke('set_chat_key',{key:null})
     onSettings({...prefs,hasKey:false})
     key='';confirmRemove=false;availability=''
   }catch(e){settingsError=String(e)}finally{keyBusy=false}
 }
 async function checkModels(){
   keyBusy=true;settingsError='';availability=''
   try{
     const available=await invoke<string[]>('chat_models')
     const listed=chatModels.filter(id=>available.includes(id))
     availability=listed.length?'Listed for this key · '+listed.join(', '):'None of these models appeared in the model list for this key.'
   }catch(e){settingsError=String(e)}finally{keyBusy=false}
 }
 function choose(id:ChatModel){onSettings({...prefs,model:id});modelMenu=false;field.focus()}
 export async function history(){
   query=''
   try{
     index=await invoke<Summary[]>('chat_index')
     dialog('Chat history')
     await tick();modal.querySelector('input')?.focus()
   }catch(e){notify(e)}
 }
 async function resume(row:Summary){
   closeDialog()
   if(page.id!==row.page)await navigate(row.page)
   await tick()
   if(row.page!==page.id)return notify('Could not open that section. Try again.')
   open=true
   await activate(page.id,row.thread)
   field?.focus()
 }
 async function deleteConversation(){
   if(!remove||remove.thread===sending)return
   try{
     const id=remove.thread
     await invoke('delete_chat',{thread:id})
     if(memory.get(remove.page)?.thread===id)memory.delete(remove.page)
     if(id===thread)fresh(true)
     await history()
   }catch(e){notify(e)}
 }
 async function review(id?:number){
   try{
     past=id!=null
     snapshot=id==null?context():await invoke<ChatContext>('chat_context',{id})
     dialog(past?'Saved context':'Question context')
   }catch(e){notify(e)}
 }
 function tryCode(code:string){
   proposed=code;targetFile=d.file;prior=d.files[targetFile]
   suggestedLine=0
   // Only offer a targeted edit for a unique, single-line Rust binding.
   const binding=(line:string)=>line.trim().match(/^let\s+(?:mut\s+)?([A-Za-z_]\w*)\s*[:=]/)?.[1]
   const name=binding(code)
   if(name&&targetFile.endsWith('.rs')&&!code.includes('\n')){
     const lines=prior.split('\n')
     const matches=lines.map((l,i)=>binding(l)===name?i:-1).filter(i=>i>=0)
     if(matches.length===1){
       suggestedLine=matches[0]+1
       lines[matches[0]]=(lines[matches[0]].match(/^\s*/)?.[0]||'')+code.trim()
       patched=lines.join('\n')
     }
   }
   dialog('Try in editor')
 }
 async function apply(replace:boolean,source=proposed){
   if(targetFile!==d.file||prior!==d.files[targetFile])return notify('The file has changed. Review your draft first.')
   if(await useSnippet(source,replace))closeDialog()
 }
 async function copy(code:string){
    try{await navigator.clipboard.writeText(code);notify('Code copied')}catch{notify('Select the code and press ⌘C to copy.')}
 }
 function send(){
   if(!question.trim()||loading||sending||!thread||activePage!==page.id)return
   if(!prefs.hasKey){settings();return}
   const turn={thread,model:prefs.model,question:question.trim(),context:context()}
   sending=thread;pending=turn.question;question='';diagnostic='';quote='';failure=''
   void bottom()
   pendingTask=(async()=>{
     try{
       await invoke('ask_oxide',{turn})
       if(thread===turn.thread)await refresh(thread)
     }catch(e){
       if(turn.thread===thread){
         failure=String(e)
         if(!question)question=turn.question
       }else notify(e)
     }finally{
       sending='';pending='';await bottom()
     }
   })()
 }
 function fill(q:string){question=q;field.focus()}
 async function stop(){await invoke('stop_chat').catch(notify)}
 export async function beforeQuit(){if(sending){await stop();await pendingTask}}
 function enter(e:KeyboardEvent){
   if(e.key==='Enter'&&!e.shiftKey&&!e.isComposing){e.preventDefault();send()}
 }
 function formatTime(t:number){return new Date(t).toLocaleString('en-US',{month:'short',day:'numeric',year:'numeric',hour:'numeric',minute:'2-digit'})}
 let moved=false,left=18,top=80
 function position(x:number,y:number){
   if(!widget||!moved)return
   left=Math.max(8,Math.min(innerWidth-widget.offsetWidth-8,x))
   top=Math.max(62,Math.min(innerHeight-widget.offsetHeight-72,y))
 }
 function drag(e:PointerEvent){
   const handle=e.currentTarget as HTMLElement,r=widget.getBoundingClientRect()
   handle.setPointerCapture(e.pointerId)
   handle.onpointermove=ev=>{moved=true;position(r.x+ev.clientX-e.clientX,r.y+ev.clientY-e.clientY)}
   handle.onlostpointercapture=()=>{handle.onpointermove=null}
 }
 async function resize(){large=!large;await tick();position(left,top);await bottom()}
</script>
<svelte:window on:keydown={escape} on:pointerdown={dismiss} on:mouseup={capture} on:resize={()=>position(left,top)} />
<button id="launcher" aria-expanded={open} aria-label={open?'Minimize chat':'Ask Oxide'} title={open?'Minimize chat':'Ask Oxide'} on:click={()=>open?hide():show()}>
 {#if open}<ChevronDown/>{:else}<MessageCircleMore/>{/if}
</button>
{#if selection}
 <button id="ask-text" style:left={sx+'px'} style:top={sy+'px'} on:mousedown|preventDefault on:click={askSelection}><MessageCircleMore/> Ask Oxide</button>
{/if}
{#if open}
 <aside id="chat" aria-label="Ask Oxide" class:large bind:this={widget} style:left={moved?left+'px':null} style:top={moved?top+'px':null} style:bottom={moved?'auto':null}>
 <div class="bar chatbar">
 <div id="handle" role="group" aria-label="Move chat" class="bar" title="Drag to move" on:pointerdown={drag}><Brand/><b>Ask Oxide</b><div class="grow"></div><span class="grip"></span></div>
 <button title="Chat history" on:click={history}><History/></button>
 <button title="New conversation" disabled={loading} on:click={()=>fresh()}><SquarePen/></button>
 <button title={large?'Compact view':'Expand'} on:click={resize}>{#if large}<Minimize2/>{:else}<Maximize2/>{/if}</button>
 <button title="Minimize" on:click={hide}><Minus/></button>
 </div>
 <button id="source-preview" title="Review the page and code included with every question" on:click={()=>review()}>
 <BookOpen/><span>{title}</span><i>+</i><CodeXml/><strong>{d.file.split('/').pop()}</strong><div class="grow"></div><Eye/>
 </button>
 <div id="thread" bind:this={threadView}>
 <div id="messages" aria-live="polite">
 {#if !items.length&&!loading&&sending!==thread}
 <div class="empty">How can I help?</div>
 <div class="prompts first">{#each prompts as q}<button on:click={()=>fill(q)}>{q}<ArrowRight/></button>{/each}</div>
 {:else if loading}<p class="subtle">Opening conversation…</p>
 {/if}
 {#each items as item}
 <div class="user"><button class="files" title="Review saved page and code" on:click={()=>review(item.id)}><BookOpen/><CodeXml/></button>{item.question}</div>
 <div class="answer">
 <div class="assistant-title bar" title={formatTime(item.time)+' · '+item.model}><Brand/></div>
 {#if item.error}
 <p class="chat-error">{item.error}</p><button class="retry" on:click={()=>fill(item.question)}>Edit and retry</button>
 {:else if item.answer}
 {#each item.answer.split(/```/) as block,i}
 {#if i%2}
 {@const code=block.replace(/^[a-z0-9_+-]*[ \t]*\r?\n/i,'').trimEnd()}
 {@const language=block.match(/^[a-z0-9_+-]+(?=\s*\n)/i)?.[0]||'Code'}
 <div class="snippet"><div class="bar">{language}<div class="grow"></div>
 <button title="Copy code" on:click={()=>copy(copyText(code,language))}><Copy/></button><button class="try" disabled={blocked} on:click={()=>tryCode(code)}>Try in editor<ArrowRight/></button></div><pre>{code}</pre></div>
 {:else if block.trim()}
 <p>{#each block.trim().split(/(`[^`\n]+`|\*\*[^*\n]+\*\*)/g) as word}{#if word.startsWith('`')&&word.endsWith('`')}<code>{word.slice(1,-1)}</code>{:else if word.startsWith('**')&&word.endsWith('**')}<strong>{word.slice(2,-2)}</strong>{:else}{word}{/if}{/each}</p>
 {/if}
 {/each}
 {:else}<p>Waiting for a response…</p>{/if}
 </div>
 {/each}
 {#if sending===thread&&sending}
 <div class="user">{pending}</div><div class="bar thinking"><LoaderCircle/>Thinking…</div>
 {/if}
 {#if failure}<p class="chat-error">{failure}</p>{/if}
 </div>
 </div>
 <div class="bottom">
 <form class="composer" on:submit|preventDefault={send}>
 {#if quote||diagnostic}<button type="button" class="chip" title="Remove extra context" on:click={()=>{quote='';diagnostic=''}}>{quote?'Selected text':'Compiler error'}<X/></button>{/if}
 <textarea id="question" autocomplete="off" maxlength="16000" aria-label="Ask Oxide" bind:this={field} bind:value={question} on:keydown={enter} placeholder={quote?'Ask about the selected text…':diagnostic?'Ask about this error…':'Ask about this page or your code…'}></textarea>
 <div class="bar">
 <div class="model-menu">
 <button type="button" id="model" title="Choose model" on:click={()=>modelMenu=!modelMenu}><span>{prefs.model}</span><ChevronDown/></button>
 {#if modelMenu}<div class="pop">
 {#each chatModels as option}<button type="button" on:click={()=>choose(option)}>{option}{#if option===prefs.model}<Check/>{/if}</button>{/each}
 <button type="button" on:click={settings}>Chat settings…</button>
 </div>{/if}
 </div>
 <div class="grow"></div>
 <button type="button" title="Chat settings" on:click={settings}><Settings2/></button>
 {#if sending}<button type="button" id="submit" title="Stop response" on:click={stop}><Square/></button>
 {:else}<button id="submit" type="submit" title="Send question" disabled={!question.trim()||loading||!thread||activePage!==page.id}><ArrowUp/></button>{/if}
 </div>
 </form>
 {#if prefs.hasKey}<div id="notice">Page and code sent to OpenAI · History saved locally</div>
 {:else}<button id="setup-key" on:click={settings}>Set up your OpenAI API key <ArrowRight/></button>{/if}
 </div>
 </aside>
{/if}
<dialog class="chat-dialog" bind:this={modal} on:close={()=>{if(!modal.open){key='';box='';confirmRemove=false;settingsError=''}}} on:cancel={e=>{if(keyBusy)e.preventDefault()}}>
 <div class="bar"><h2>{box}</h2><div class="grow"></div><button title="Close" disabled={keyBusy} on:click={closeDialog}><X/></button></div>
 {#if box==='Chat settings'}
 <form on:submit|preventDefault={saveSettings}>
 <div class="eyebrow">OpenAI</div>
 <label>API key<input autocomplete="off" type="password" bind:value={key} placeholder={prefs.hasKey?'Saved in Keychain · Enter a replacement':'Paste your OpenAI API key'} disabled={keyBusy} /></label>
 <div class="bar"><small>Stored in macOS Keychain.</small><div class="grow"></div>
 {#if prefs.hasKey}<button type="button" class="danger" disabled={keyBusy} on:click={()=>confirmRemove?forgetKey():confirmRemove=true}>{confirmRemove?'Confirm removal':'Remove key'}</button>
 {:else}<button type="button" class="link" on:click={()=>invoke('external',{url:'https://platform.openai.com/api-keys'}).catch(notify)}>Get API key ↗</button>{/if}
 </div>
 <label>Model<select id="chat-models" bind:value={model}>{#each chatModels as option}<option value={option}>{option}</option>{/each}</select></label>
 <div class="bar"><small>Switch models in the chat at any time.</small><div class="grow"></div>
 <button type="button" class="link" title="Check models using the saved key" disabled={keyBusy||!prefs.hasKey||!!key} on:click={checkModels}><RefreshCw/>Check access</button></div>
 {#if availability&&!key}<small role="status">{availability}</small>{/if}
 <p>Every question sends the open section, active editor file and recent conversation to OpenAI. Selected text and compiler errors are included when attached. Review the context before sending sensitive content.</p>
 <p>History is saved on this Mac. OpenAI API usage is billed separately from ChatGPT.</p>
 {#if settingsError}<p class="chat-error">{settingsError}</p>{/if}
 <button class="cta" disabled={keyBusy||!model.trim()}>{keyBusy?'Working…':'Save settings'}</button>
 </form>
 {:else if box==='Chat history'}
 <label class="bar search-chat"><Search/><input placeholder="Search by section or first question" aria-label="Search conversations" bind:value={query}/></label>
 <small>Saved on this Mac · {index.length} {index.length===1?'conversation':'conversations'}</small>
 {#each matches as row}
 <div class="bar chat-row">
 <button class="entry" on:click={()=>resume(row)}><span>{row.question}</span><small>{row.title}</small><small>{formatTime(row.time)} · {row.count} {row.count===1?'question':'questions'}</small></button>
 <button title="Delete conversation" disabled={sending===row.thread} on:click={()=>{remove=row;box='Delete conversation'}}><Trash2/></button>
 </div>
 {:else}<p>{index.length?'No matching conversations.':'Your conversations will appear here after you ask a question.'}</p>{/each}
 {:else if box==='Delete conversation'&&remove}
 <p>Delete “{remove.question.slice(0,100)}” and its saved page and code snapshots? This cannot be undone.</p>
 <div class="bar"><button on:click={()=>box='Chat history'}>Cancel</button><button class="cta" on:click={deleteConversation}>Delete conversation</button></div>
 {:else if box==='Try in editor'}
 <p>Review this suggestion for <strong>{targetFile}</strong>. Your current draft will be saved in Attempts before the change. Code runs only when you choose Run.</p>
 <pre>{proposed}</pre>
 <div class="bar apply">
 {#if suggestedLine}
 <button disabled={blocked} on:click={()=>apply(false)}>Insert at selection</button><button class="cta" disabled={blocked} on:click={()=>apply(true,patched)}>Replace line {suggestedLine}</button>
 {:else}
 <button disabled={blocked} on:click={()=>apply(true)}>Replace file</button><button class="cta" disabled={blocked} on:click={()=>apply(false)}>Insert at selection</button>
 {/if}
 </div>
 {:else if snapshot}
 <p>{past?'Saved with this question. Your current editor is unchanged.':'Every question includes both the current page and the active file. Recent questions and answers in this chat are also included.'}</p>
 <h3 class="bar"><BookOpen/>{snapshot.title}</h3><div class="excerpt">{snapshot.text}</div>
 <h3 class="bar"><CodeXml/>{snapshot.file}</h3><pre>{snapshot.source||'Empty file'}</pre>
 {#if snapshot.selection}<h3>Selected text</h3><div class="excerpt">{snapshot.selection}</div>{/if}
 {#if snapshot.diagnostic}<h3>Compiler error</h3><pre>{snapshot.diagnostic}</pre>{/if}
 <button class="cta" on:click={closeDialog}>Done</button>
 {/if}
</dialog>
