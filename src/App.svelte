<script lang="ts">
 import {onMount,tick} from 'svelte'
 import {invoke,Channel} from '@tauri-apps/api/core'
 import {getCurrentWindow} from '@tauri-apps/api/window'
 import {listen} from '@tauri-apps/api/event'
 import {PanelLeft,BookOpen,History,Columns2,AlignLeft,CodeXml,CheckCheck,Bookmark,ChevronLeft,ChevronRight,ChevronDown,Check,Settings2,Lightbulb,RotateCcw,Play,Square,Trash2,X,Terminal,NotebookPen,FolderOpen,Pin,Send,Search,Download,FilePlus2,ArrowRight,ArrowLeft,TriangleAlert,SquareCheck,Sun,Moon,Monitor,MessageCircleMore} from 'lucide-svelte'
 import Brand from './Brand.svelte'
 import Chat from './Chat.svelte'
 import {bookPositions,chatPreferences,type ChatPreferences} from './chat'
 import Editor from './Editor.svelte'
 import {landscape} from './landscape.js'
 import {fresh,initial,scratch,tips,type Page,type Book,type Session,type Theme,type Draft,type Example,type Entry,type Attempt,type Issue,type Position} from './model'

 const themes = [
   {id:'light',name:'Light',icon:Sun},
   {id:'dark',name:'Dark',icon:Moon},
   {id:'system',name:'System',icon:Monitor}
 ] as const
 const appearance=window.matchMedia('(prefers-color-scheme: dark)')
 let chat:Chat
 let positions:ReturnType<typeof bookPositions>=[]
 let fraction=0
 function measure(){
   if(!paper||s.mode==='code')return
   const range=paper.scrollHeight-paper.clientHeight
   fraction=range<=1?(s.complete.includes(s.page)?1:0):Math.max(0,Math.min(1,paper.scrollTop/range))
 }
 function settingsChanged(prefs:ChatPreferences){s.chat=prefs;dirty()}
 async function useSnippet(source:string,replace:boolean){
   if(busy||switching)return false
   const key=s.key,file=d.file,before=d.files[file]
   if(!await persist({title:'Before chat suggestion',time:Date.now(),draft:d}))return false
   if(key!==s.key||file!==d.file||before!==d.files[file]||busy||switching)return false
   if(s.mode==='read')s.mode='both'
   if(replace)editor.replace(source)
   else editor.insert(source)
   editor.focus()
   notify('Draft saved in Attempts. Review the change before running it.')
   return true
 }
 let systemDark=appearance.matches
 let fullscreen=false
 let book:Book, s=initial(), d=fresh(scratch), error='', loaded=false, editor:Editor
 let paper:HTMLDivElement, article:HTMLElement, terminal:HTMLDivElement, inputBox:HTMLInputElement
 let dialog:HTMLDialogElement, panel='', menu='', msg='', search='', filter='All', newFile='', detail:Attempt|null=null
 let tool='', tab='Terminal', entries:Entry[]=[], moreHistory=false, line=1,col=1, revision=0
 let busy=false, switching=false, active=false, input='', closing=false, restoring=false, eof=false
 let stored='Saved', debounce=0, toastTimer=0, pending=Promise.resolve(), explanation='', selected:Issue|undefined
 let searchIndex:string[]=[],backstack:string[]=[],confirmAction='',toolPath=''
 let stopWait:Promise<void>=Promise.resolve(), runEnded=()=>{}
 const operations=['Run','Check','Build','Test','Format']
 const clone=<T,>(v:T):T=>JSON.parse(JSON.stringify(v))
 const defaultPage:Page={id:'title-page',chapter:0,num:'',title:'',html:'',examples:[]}
 $: dark=s.theme==='dark'||(s.theme==='system'&&systemDark)
 $: document.documentElement.classList.toggle('dark',dark)
 function changeTheme(theme:Theme){
   s.theme=theme
   dirty()
 }
 $: page=book?.pages.find(p=>p.id===s.page)??defaultPage
 $: idx=book?.pages.indexOf(page)??0
 $: chapter=book?.pages.find(p=>p.num===String(page.chapter))?.title
 $: location=positions[idx]
 $: percentage=location?Math.min(100,location.base+fraction*location.width):0
 $: sectionName=page.num.includes('.')?'Ch. '+page.chapter+' / '+page.num:page.num?'Ch. '+page.num:page.id.startsWith('appendix')?'App. '+(page.title.match(/^([A-G]) -/)?.[1]||''):idx===0?'Title':page.title
 $: progress=book?s.complete.length/book.pages.length*100:0
 $: issue=d.stale?undefined:d.issues.find(i=>i.level==='error'&&i.span)
 function projectName(key:string){
   if(key==='scratch')return 'Playground'
   const host=book?.pages.find(p=>p.examples.some(ex=>ex.key===key))
   const step=host?.examples.findIndex(ex=>ex.key===key)??0
   const listing=key.match(/\/listing-(\d+)-(\d+)$/)
   if(listing)return 'Listing '+Number(listing[1])+'-'+Number(listing[2])
   return host?host.title+' · '+(step+1):key
 }
 $: projectTitle=book?projectName(s.key):''
 $: lessonTips=tips(s.key,Number(s.key.slice(2,4))||page.chapter,selected||issue)
 $: results=book?.pages.filter((p,i)=>(filter==='All'||(filter==='Bookmarks'?s.bookmarks.includes(p.id):filter==='Notes'?!!s.notes[p.id]:s.complete.includes(p.id)))&&searchIndex[i]?.includes(search.toLowerCase().trim()))||[]
 $: if(loaded && article) updateButtons(page,s.key)
 function updateButtons(p:Page,key:string){
   tick().then(()=>article?.querySelectorAll<HTMLButtonElement>('[data-example]').forEach((el,i)=>{
     el.textContent=p.examples[i]?.key===key?'Go to editor →':'Open in editor →'
   }))
 }
 function notify(text:unknown){msg=String(text);clearTimeout(toastTimer);toastTimer=window.setTimeout(()=>msg='',3700)}
 function dirty(){
   if(!loaded)return
   stored='Saving…'
   clearTimeout(debounce)
   debounce=window.setTimeout(()=>void persist(),240)
 }
 // Serialize writes so fast navigation and a late autosave cannot reorder drafts.
 async function persist(attempt?:Attempt){
   clearTimeout(debounce)
   if(!loaded)return true
   const payload={session:JSON.stringify(s),project:s.key,draft:JSON.stringify(d),attempt:attempt?JSON.stringify(attempt):null}
   stored='Saving…'
   let ok=true
   const task=pending.then(()=>invoke<void>('save',payload)).catch(e=>{stored='Save failed';ok=false;notify('Save failed. '+e)})
   pending=task
   await task
   if(ok&&pending===task)stored='Saved'
   return ok
 }
 async function load<T>(id:string,fallback:T):Promise<T>{
   const value=await invoke<string|null>('load_item',{id})
   return value?JSON.parse(value):fallback
 }
 async function tools(){
   try{tool=await invoke('tool_info',{bin:s.bin})}catch(e){tool=String(e)}
 }
 async function quit(){
   if(closing)return
   closing=true
   try{
     await chat?.beforeQuit()
     if(busy){await control('stop');await stopWait}
     remember()
     if(await persist())await invoke('finish_quit')
     else closing=false
   }catch(e){notify(e);closing=false}
 }
 onMount(()=>{
   const followSystem=()=>systemDark=appearance.matches
   appearance.addEventListener('change',followSystem)
   let unlisten=()=>{},unresize=()=>{}
   ;(async()=>{
     s={...initial(),...await load<Session>('session',initial())}
     s.chat=chatPreferences(s.chat)
     book=await (await fetch('/book/catalog.json')).json()
     book.projects.scratch=scratch
     positions=bookPositions(book.pages)
     searchIndex=book.pages.map(p=>(p.num+' '+p.title+' '+p.html.replace(/<[^>]+>/g,' ')).replace(/\s+/g,' ').toLowerCase())
     if(!book.pages.some(p=>p.id===s.page))s.page=book.pages[0].id
     if(!book.projects[s.key])s.key='scratch'
     d=await load(s.key,fresh(book.projects[s.key]))
     if(d.status==='Running')d.status='Interrupted'
     toolPath=s.bin
     loaded=true;restoring=true
     await tick()
     restorePosition()
     unlisten=await listen('before-quit',quit)
     const win=getCurrentWindow()
     const updateChrome=async()=>{fullscreen=await win.isFullscreen()}
     unresize=await win.onResized(updateChrome)
     await updateChrome()
     await invoke('ready')
     void tools()
   })().catch(e=>error=String(e))
   return ()=>{unlisten();unresize();appearance.removeEventListener('change',followSystem)}
 })
 function remember(){
   if(!paper||restoring||s.mode==='code')return
   measure()
   const top=paper.getBoundingClientRect().top
   const index=Array.from(article.children).findIndex(el=>el.getBoundingClientRect().bottom>top)
   s.scroll[s.page]={index,offset:index<0?0:article.children[index].getBoundingClientRect().top-top,y:paper.scrollTop}
   dirty()
 }
 function restorePosition(hash=''){
   const pos=s.scroll[s.page]
   const anchor=hash?Array.from(article.querySelectorAll('[id]')).find(el=>el.id===hash):null
   if(anchor)paper.scrollTop+=anchor.getBoundingClientRect().top-paper.getBoundingClientRect().top-16
   else if(pos?.y && article.children[pos.index])paper.scrollTop+=article.children[pos.index].getBoundingClientRect().top-paper.getBoundingClientRect().top-pos.offset
   else paper.scrollTop=pos?.y||0
   restoring=false
   measure()
 }
 async function navigate(id:string,hash='',record=true){
   const target=book.pages.find(p=>p.id===id)
   if(!target||switching)return
   remember()
   if(record&&s.page!==id)backstack=[...backstack,s.page]
   if(!await persist())return
   closePanel()
   restoring=true
   s.page=id
   if(s.mode==='code')s.mode='both'
   await tick()
   restorePosition(hash)
   if(!s.pinned&&!busy){
     const key=s.choices[id]
     const ex=target.examples.find(x=>x.key===key)||target.examples.find(x=>x.file.endsWith('.rs'))||target.examples[0]
     if(ex)await openProject(ex,false)
   }
   dirty()
 }
 function changeMode(mode:string){remember();s.mode=mode;dirty();if(mode!=='code')tick().then(()=>restorePosition())}
 async function bookClick(e:MouseEvent){
   const t=e.target as Element
   const button=t.closest('button')
   if(button?.dataset.example!=null)await openProject(page.examples[Number(button.dataset.example)])
   if(button?.dataset.copy){
     const code=button.closest('.sample')!.querySelector('pre')!.textContent||''
     try{await navigator.clipboard.writeText(code);notify('Copied')}catch{notify('Select the text and press ⌘C to copy.')}
   }
   const link=t.closest('a')?.getAttribute('href')
   if(!link)return
   e.preventDefault()
   if(/^https?:/.test(link)){await invoke('external',{url:link}).catch(notify);return}
   const [file,hash]=link.split('#')
   const id=file.replace(/^\.\//,'').replace(/\.(md|html)$/,'')||s.page
   if(book.pages.some(p=>p.id===id))await navigate(id,decodeURIComponent(hash||''))
   else await invoke('external',{url:new URL(link,'https://doc.rust-lang.org/book/').href}).catch(notify)
 }
 async function openProject(ex:Example,focus=true){
   if(busy||switching){notify('Stop the current task before switching projects.');return}
   switching=true
   try{
     closePanel()
     if(ex.key!==s.key){
       if(!await persist())return
       const next=await load(ex.key,fresh(book.projects[ex.key],ex.file))
       s.key=ex.key
       d=next
       revision++
     }
     if(focus){
       if(d.files[ex.file]!=null)d.file=ex.file
       if(s.mode==='read')s.mode='both'
     }
     if(ex.key!=='scratch')s.visited[ex.key]??=s.page
     s.choices[s.page]=ex.key
     tab='Terminal';input='';selected=undefined
     await tick()
     if(focus)editor.focus(ex.line)
     dirty()
   }catch(e){notify(e)}finally{switching=false}
 }
 function edit(text:string){
    d.files[d.file]=text
    if(d.command)d.stale=true
    dirty()
 }
 function move(p:Position,l:number,c:number){d.positions[d.file]=p;line=l;col=c;dirty()}
 function toggle(list:'bookmarks'|'complete'){
   const has=s[list].includes(s.page)
   s[list]=has?s[list].filter(x=>x!==s.page):[...s[list],s.page]
   notify(list==='bookmarks'?(has?'Bookmark removed':'Bookmark added'):(has?'Marked as unread':'Section completed'))
   if(list==='complete')measure()
   dirty()
 }
 function closePanel(){panel='';menu='';dialog?.close()}
 async function show(name:string){
   menu='';panel=name;detail=null;newFile=''
   if(name==='Contents'){search='';filter='All'}
   if(name==='Settings')toolPath=s.bin
   await tick()
   if(!dialog.open)dialog.showModal()
   const body=dialog.querySelector('.drawer')
   if(body)body.scrollTop=0
   if(name==='Contents'){
     dialog.querySelector('input')?.focus()
     dialog.querySelector('.current')?.scrollIntoView({block:'center'})
   }
   if(name==='Notes')dialog.querySelector('textarea')?.focus()
   if(name==='Attempts')await history()
 }
 function filePick(f:string){d.file=f;closePanel();dirty();tick().then(()=>editor.focus())}
 function addFile(){
   const f=newFile.trim()
   if(!f||!f.split('/').every(part=>/^[\w-][\w.-]*$/.test(part)&&part!=='target')||f in d.files||Object.keys(d.files).some(p=>p.startsWith(f+'/')||f.startsWith(p+'/'))){notify('Enter a new relative file path such as src/utils.rs.');return}
   d.files[f]='';filePick(f)
 }
 async function history(append=false){
   const rows=await invoke<Entry[]>('attempts',{project:s.key,offset:append?entries.length:0})
   entries=append?[...entries,...rows]:rows;moreHistory=rows.length===50
 }
 async function inspect(id:number){
   const snap=JSON.parse(await invoke<string>('snapshot',{id}))
   if(panel!=='Attempts')await show('Attempts')
   detail=snap
   await tick();dialog.querySelector('.drawer')?.scrollTo(0,0)
 }
 async function replaceDraft(next:Draft){
   if(busy||!await persist({title:'Previous draft',time:Date.now(),draft:d}))return
   d=clone(next);revision++;tab='Terminal';closePanel();dirty()
 }
 async function executeConfirm(){
    if(confirmAction==='Reset')await replaceDraft(fresh(book.projects[s.key],d.file in book.projects[s.key]?d.file:undefined))
    else{
      const next=clone(d)
      delete next.files[next.file];next.file=Object.keys(next.files)[0];next.stale=true
      await replaceDraft(next)
    }
 }
 async function hints(problem?:Issue){
    selected=problem;explanation=''
    await show(problem?'Explain error':'Hints')
    if(problem?.code){
      explanation=await invoke<string>('rust_help',{bin:s.bin,code:problem.code}).catch(()=> '')
    }
 }
 async function locate(item:Issue){
   const span=item.span
   if(!span)return
   const name=Object.keys(d.files).find(f=>span.file_name===f||span.file_name.endsWith('/'+f))
   if(!name)return
   d.file=name;closePanel();if(s.mode==='read')s.mode='both'
   await tick();editor.focus(span.line_start,span.column_start)
 }
 async function control(action:string,text=''){await invoke('control',{action,text}).catch(notify)}
 function sendInput(){void control('input',input);d.output+=input+'\n';input='';scrollEnd()}
 function scrollEnd(){tick().then(()=>{if(terminal)terminal.scrollTop=terminal.scrollHeight})}
 async function run(label:string,approved=false){
   menu=''
   if(busy||switching)return
   if(s.mode==='read')s.mode='both'
   if(label==='Format'){
     if(!d.file.endsWith('.rs'))return notify('Open a Rust source file to format it.')
     const original=d.files[d.file],target=d.file
     try{
       const formatted=await invoke<string>('format_source',{text:original,bin:s.bin})
       if(target===d.file&&d.files[target]===original){editor.replace(formatted);notify('Formatted with rustfmt')}
     }catch(e){notify(e)}
     return
   }
   const thirdParty=Object.entries(d.files).some(([p,v])=>p.endsWith('Cargo.toml')&&/\[.*dependencies.*\]\s*[^\s#\[]/.test(v))
   if(!approved&&thirdParty&&!s.choices['trusted:'+s.key]){
     confirmAction=label;await show('Dependencies');return
   }
   closePanel()
   tab='Terminal';busy=true;active=false;eof=false;input=''
   stopWait=new Promise(resolve=>runEnded=resolve)
   const op=label.toLowerCase(),time=Date.now()
   d.stale=false;d.issues=[];d.status='Running';d.output='';d.command='cargo '+op+((op==='run'||op==='test')&&d.args?' -- '+d.args:'')
   const saved=clone(d)
   if(!await persist()){busy=false;runEnded();return}
   const events=new Channel<{kind:string,text:string,message:Issue,error?:string}>()
   let ended=false
   async function finish(failure?:string){
     if(ended)return
     ended=true;active=false
     d.status=failure==='Stopped'?'Stopped':failure?'Failed':'Success'
     if(failure)d.output+='\n'+failure+'\n'
     const snap={...saved,output:d.output,issues:d.issues,status:d.status}
     const code=d.issues.find(i=>i.level==='error')?.code
     await persist({time,title:label+' · '+(code||d.status),draft:snap})
     busy=false;runEnded()
     if(tab==='Attempts')void history()
     scrollEnd()
   }
   events.onmessage=e=>{
     if(e.kind==='started'){active=true;tick().then(()=>inputBox?.focus())}
     if(e.kind==='diagnostic'){d.issues=[...d.issues,e.message];d.output+=e.message.text}
     if(e.kind==='text')d.output+=e.text
     if(e.kind==='done')void finish(e.error)
     scrollEnd()
   }
   try{
     await invoke('execute_project',{req:{files:saved.files,operation:op,arguments:saved.args,bin:s.bin,ignore_case:saved.ignoreCase},events})
   }catch(e){await finish(String(e))}
 }
 function drag(e:PointerEvent,vertical=false){
   const handle=e.currentTarget as HTMLElement
   handle.setPointerCapture(e.pointerId)
   document.body.style.userSelect='none'
   handle.onpointermove=(ev)=>{
     const r=document.getElementById('desk')!.getBoundingClientRect()
     if(vertical)s.height=Math.min(68,Math.max(20,(r.bottom-ev.clientY)*100/r.height))
     else s.ratio=Math.min(66,Math.max(34,ev.clientX*100/window.innerWidth))
     dirty()
   }
   handle.onlostpointercapture=()=>{handle.onpointermove=null;document.body.style.userSelect=''}
 }
 function shortcuts(e:KeyboardEvent){
   if((e.target as Element)?.closest('#chat,.chat-dialog'))return
   if(e.key==='Escape'){menu='';return}
   if(panel)return
   if((e.metaKey||e.ctrlKey)&&e.key==='Enter'){e.preventDefault();if(busy)void control('stop');else void run('Run')}
   if(e.metaKey&&e.key==='s'){e.preventDefault();void persist()}
   if(e.metaKey&&e.key==='k'){e.preventDefault();void show('Contents')}
   if(e.metaKey&&e.key==='b'){e.preventDefault();void show('Files')}
   if(e.metaKey&&e.shiftKey&&e.key.toLowerCase()==='f'){e.preventDefault();void run('Format')}
 }
</script>
<svelte:window on:resize={measure} on:keydown={shortcuts} on:pointerdown={e=>{if(!(e.target as Element).closest('.popup'))menu=''}}/>
{#if error}
 <div class="boot"><Brand/><h2>Oxide couldn’t open your study session.</h2><p>{error}</p></div>
{:else if !loaded}
 <div class="boot"><Brand/><p>Opening your book…</p></div>
{:else}
<div id="shell" class:fullscreen data-view={s.mode} style:--ratio={s.ratio+'%'} style:--console={s.height+'%'} style:--size={s.size+'px'}>
<header class="bar" data-tauri-drag-region="deep">
 <Brand/><div class="sep"></div>
 <button id="index" title="Table of contents · ⌘K" on:click={()=>show('Contents')}><PanelLeft/>Contents</button>
 {#if backstack.length}<button title="Go back" on:click={()=>{const last=backstack.pop();backstack=[...backstack];if(last)void navigate(last,'',false)}}><ArrowLeft/></button>{/if}
 <button class="bar book" title="About this book" on:click={()=>show('About')}><BookOpen/>The Rust Programming Language</button>
 <div class="grow"></div>
 <button class:fail={stored==='Save failed'} id="session" title="Save now · ⌘S" on:click={()=>persist()}>{#if stored==='Save failed'}<TriangleAlert/>{:else}<CheckCheck/>{/if}<span>{stored}</span></button>
 <button title="Attempt history" on:click={()=>show('Attempts')}><History/></button>
 <button id="theme" title={dark?'Switch to light mode':'Switch to dark mode'} aria-label="Dark mode" aria-pressed={dark} on:click={()=>changeTheme(dark?'light':'dark')}>
 {#if dark}<Sun/>{:else}<Moon/>{/if}
 </button>
 <button title="Settings"  on:click={()=>show('Settings')}><Settings2/></button>
 <div class="sep"></div>
 <div class="bar" id="views">
 {#each ['read','both','code'] as mode,i}
 <button title={['Reader only','Book and editor','Editor only'][i]} aria-pressed={s.mode===mode} on:click={()=>changeMode(mode)}><svelte:component this={[AlignLeft,Columns2,CodeXml][i]}/></button>
 {/each}
 </div>
</header>
<main>
<section id="reader" aria-label="Book">
 <div id="paper" bind:this={paper} on:scroll={remember}>
 <div class="hero"><canvas use:landscape={dark} aria-hidden="true"></canvas>
 <div class="inner"><div class="eyebrow">{page.chapter?'Chapter '+String(page.chapter).padStart(2,'0'):page.id.startsWith('appendix')?'Appendix':'Rust 2024 Edition'}</div>
 <div id="chapter">{chapter||'The Rust Programming Language'}</div></div></div>
 <!-- svelte-ignore a11y_click_events_have_key_events a11y_no_noninteractive_element_interactions -->
 <article bind:this={article} on:click={bookClick}>
 {@html page.html}
 <div class="end">
 <button class="help" on:click={()=>hints()}><Lightbulb/>Hints</button>
 <button class="done" class:marked={s.complete.includes(s.page)} on:click={()=>toggle('complete')}><SquareCheck/>{s.complete.includes(s.page)?'Completed':'Mark as read'}</button>
 </div>
 </article>
 </div>
 <div class="bar leaf">
 <div class="launcher-space"></div>
 <div class="popup">
 <button title="Text size" style="font:19px Georgia" on:click={()=>menu=menu==='font'?'':'font'}>Aa</button>
 {#if menu==='font'}<div class="pop up">{#each [16,18,20,22,24] as n}<button on:click={()=>{remember();s.size=n;menu='';tick().then(()=>restorePosition());dirty()}}>{n} px {#if s.size===n}<Check/>{/if}</button>{/each}</div>{/if}
 </div>
 <button id="mark" aria-pressed={s.bookmarks.includes(s.page)} title="Bookmark this section" on:click={()=>toggle('bookmarks')}><Bookmark/></button>
 <button title="Section notes" class:marked={s.notes[s.page]} on:click={()=>show('Notes')}><NotebookPen/></button>
 <div class="grow"></div>
 <button title="Previous section" disabled={!idx} on:click={()=>navigate(book.pages[idx-1].id)}><ChevronLeft/></button>
 <button id="pages" class="bar" title={page.title+' · Section '+(idx+1)+' of '+book.pages.length+' · Position by text length'} on:click={()=>show('Contents')}><span>{sectionName}</span><div id="progress"><div id="fill" style:width={percentage+'%'}></div></div><span class="percent">{percentage.toFixed(1)}%</span></button>
 <button id="next" title={book.pages[idx+1]?.title||'Contents'} on:click={()=>idx===book.pages.length-1?show('Contents'):navigate(book.pages[idx+1].id)}><span>{idx===book.pages.length-1?'Contents':'Next'}</span><ChevronRight/></button>
 </div>
</section>
<button id="split" aria-label="Resize reader" on:pointerdown={e=>drag(e)} on:dblclick={()=>{s.ratio=51;dirty()}} on:keydown={e=>{if(e.key.startsWith('Arrow')){s.ratio=Math.min(66,Math.max(34,s.ratio+(e.key==='ArrowRight'?2:-2)));dirty()}}}></button>
<section id="desk" aria-label="Practice">
 <div id="files" class="bar">
 <button class="bar file" title="Project files · ⌘B" on:click={()=>show('Files')}><CodeXml/><span>{d.file.split('/').pop()}</span><ChevronDown/></button>
 <div class="grow"></div>
 <button class:lit={s.pinned} aria-pressed={s.pinned} title="Keep this project open while reading other sections" on:click={()=>{s.pinned=!s.pinned;dirty();notify(s.pinned?'Project pinned across sections':'Sections will open their own examples')}}><Pin/></button>
 <button title="Restore original project" disabled={busy} on:click={()=>{confirmAction='Reset';show('Reset project')}}><RotateCcw/></button>
 <button title="Hints" on:click={()=>hints()}><Lightbulb/></button>
 <div class="popup">
 <div id="actions" class="bar">
 {#if busy}<button on:click={()=>control('stop')}><Square/>Stop</button>
 {:else}<button id="run" on:click={()=>run('Run')}><Play/> Run <kbd>⌘↵</kbd></button>
 <button id="more" title="Run options" on:click={()=>menu=menu==='run'?'':'run'}><ChevronDown/></button>{/if}
 </div>
 {#if menu==='run'}<div class="pop right-menu">
 {#each operations as label}<button on:click={()=>run(label)}>{label}<small>{label==='Format'?'rustfmt':'cargo '+label.toLowerCase()}</small></button>{/each}
 <button on:click={()=>show('Run settings')}><Settings2/> Run settings</button>
 </div>{/if}
 </div>
 </div>
 {#key s.key+':'+d.file+':'+revision}
 <Editor bind:this={editor} file={d.file} text={d.files[d.file]} pos={d.positions[d.file]} issues={d.stale?[]:d.issues} change={edit} {move}/>
 {/key}
 <div id="status" class="bar"><button title="Project files" on:click={()=>show('Files')}><FolderOpen/>{projectTitle}</button><div class="grow"></div><span>Ln {line}, Col {col}</span><span>{d.file.endsWith('.rs')?'Rust 2024':d.file.split('.').pop()?.toUpperCase()}</span></div>
 <button id="height" aria-label="Resize terminal" on:pointerdown={e=>drag(e,true)} on:dblclick={()=>{s.height=41;dirty()}} on:keydown={e=>{if(e.key.startsWith('Arrow')){s.height=Math.min(68,Math.max(20,s.height+(e.key==='ArrowUp'?3:-3)));dirty()}}}></button>
 <div id="terminal">
 <div id="tabs" class="bar">
 <button aria-pressed={tab==='Terminal'} on:click={()=>tab='Terminal'}><Terminal/>Terminal</button>
 <button aria-pressed={tab==='Attempts'} on:click={()=>{tab='Attempts';history()}}><History/>Attempts</button>
 <div class="grow"></div>
 <small class:ok={!d.stale&&d.status==='Success'} class:err={!d.stale&&d.status==='Failed'}>{d.stale?'Last run · edited':d.status}</small>
 <button title="Run settings" on:click={()=>show('Run settings')}><Settings2/></button>
 <button id="clear" disabled={busy} title="Clear terminal" on:click={()=>{tab='Terminal';d.output='';d.issues=[];d.command='';d.status='';d.stale=false;dirty()}}><Trash2/></button>
 </div>
 <div id="output" bind:this={terminal}>
 {#if tab==='Terminal'}
 {#if d.command}<pre class="command"><span class="ok">❯ </span>{d.command}</pre>{/if}
 {#if d.command||d.output}
 <pre>{d.output}</pre>
 {#if !busy&&!d.stale}
 <div class="issue-list">
 {#each d.issues.filter(i=>i.span).slice(0,12) as item}
 <button class="location" on:click={()=>locate(item)}>{item.code||item.level} · {item.span?.file_name}:{item.span?.line_start}<ArrowRight/></button>
 {/each}
 </div>
 {#if issue}<button class="hint" on:click={()=>hints(issue)}><Lightbulb/>Explain error</button>
 <button class="hint" on:click={()=>chat.askError(issue?.text||issue?.summary||'')}><MessageCircleMore/>Ask Oxide</button>{/if}
 {/if}
 {:else}
 <div class="terminal-welcome"><div class="bar"><span class="ok">❯</span> Ready to practice</div>
 <p>Run the code with <kbd>⌘↵</kbd> or choose Check, Build or Test from the Run menu.</p>
 <button class="location" on:click={()=>show('Run settings')}><Settings2/>Run settings</button></div>
 {/if}
 {:else}
 {#if !entries.length}<p class="dim">Run this project to see your attempts here.</p>{/if}
 {#each entries as row}<button class="attempt" on:click={()=>inspect(row.id)}>{row.title}<small>{new Date(row.time).toLocaleString('en-US')}</small><ChevronRight/></button>{/each}
 {#if moreHistory}<button on:click={()=>history(true)}>Show more</button>{/if}
 {/if}
 </div>
 {#if active&&!eof}
 <form class="stdin bar" on:submit|preventDefault={sendInput}>
 <span>❯</span><input bind:this={inputBox} bind:value={input} placeholder="Send input to the program…" aria-label="Program input" autocomplete="off"/>
 <button type="submit" title="Send input"><Send/></button><button type="button" on:click={()=>{eof=true;control('eof')}}>EOF</button>
 </form>
 {/if}
 </div>
</section>
</main>
<Chat bind:this={chat} {page} {d} {article} prefs={s.chat} onSettings={settingsChanged} {navigate} {notify} {useSnippet} blocked={busy||switching||closing} />
<dialog bind:this={dialog} on:close={()=>panel=''} on:click={e=>{if(e.target===dialog)closePanel()}} class:right={!['Contents','Notes','Hints','Explain error','About'].includes(panel)}>
 <div class="drawer">
 <div class="bar drawer-title" data-tauri-drag-region="deep"><h2>{panel}</h2><div class="grow"></div><button title="Close" on:click={closePanel}><X/></button></div>
 {#if panel==='Contents'}
 <div class="toc-controls">
 <div class="bar reading-progress"><div><div style:width={progress+'%'}></div></div>{s.complete.length} of {book.pages.length} sections read</div>
 <label class="bar find"><Search/><input placeholder="Search the book" type="search" bind:value={search}/></label>
 <div class="bar filters">
 {#each ['All','Bookmarks','Notes','Read'] as option}<button class:chosen={filter===option} on:click={()=>filter=option}>{option}</button>{/each}
 </div>
 </div>
 {#each results as item}
 <button class="item" class:current={item.id===page.id} class:chapter={!item.num.includes('.')} on:click={()=>navigate(item.id)}>
 <small>{item.num||'·'}</small><span>{item.title}{#if filter==='Notes'}<small class="note-text">{s.notes[item.id].slice(0,90)}</small>{/if}</span>
 <div class="grow"></div>{#if s.bookmarks.includes(item.id)}<Bookmark/>{/if}{#if s.complete.includes(item.id)}<Check/>{/if}</button>
 {:else}<p>No matching sections.</p>{/each}
 <button class="cta" on:click={()=>show('About')}>About this book</button>
 {:else if panel==='Notes'}
 <div class="eyebrow">{page.num} {page.title}</div>
 <textarea placeholder="Write down a question, a useful shortcut, or an idea to try…" aria-label="Section notes" bind:value={s.notes[s.page]} on:input={dirty}></textarea>
 <p>Notes are saved with this section. Find them in Contents → Notes.</p>
 {:else if panel==='Hints'||panel==='Explain error'}
 <div class="eyebrow">{selected?.code||projectTitle}{selected?.span?' · Line '+selected.span.line_start:''}</div>
 {#if selected}<p>{selected.summary}</p><button class="help" on:click={()=>locate(selected!)}>Go to source <ArrowRight/></button>{/if}
 <p>Try predicting the result before you change the code.</p>
 {#each lessonTips as clue,i}
 <details open={d.hints.includes(i)} on:toggle={e=>{const open=e.currentTarget.open;if(open!==d.hints.includes(i)){d.hints=open?[...d.hints,i]:d.hints.filter(n=>n!==i);dirty()}}}><summary>Hint {i+1}</summary><p>{clue}</p></details>
 {/each}
 {#if (selected?.code==='E0384'||s.key.includes('variables-are-immutable'))&&d.files[d.file]?.includes('let x = 5;')}
 <details><summary>Show a possible solution</summary><pre>let mut x = 5;</pre><button class="cta" on:click={()=>{editor.replace(d.files[d.file].replace('let x = 5;','let mut x = 5;'));closePanel()}}>Try in editor</button></details>
 {/if}
 {#if explanation}<details><summary>Full rustc explanation</summary><pre class="explanation">{explanation}</pre></details>{/if}
 {:else if panel==='Files'}
 <div class="eyebrow">{projectTitle}</div>
 {#each Object.keys(d.files).sort() as file}
 <div class="bar"><button class="item" class:current={file===d.file} on:click={()=>filePick(file)}>{file}</button>
 {#if file!=='Cargo.toml'}<button disabled={busy} title={'Remove '+file} on:click={()=>{d.file=file;confirmAction='Remove';show('Remove file')}}><Trash2/></button>{/if}</div>
 {/each}
 <form class="bar add" on:submit|preventDefault={addFile}><input placeholder="src/utils.rs" aria-label="New file path" bind:value={newFile}/><button type="submit"><FilePlus2/>Add file</button></form>
 <button class="item" on:click={()=>invoke<string|null>('export_project',{files:d.files}).then(path=>{if(path){closePanel();notify('Project exported')}}).catch(notify)}><Download/>Export Cargo project…</button>
 <button class="item" on:click={()=>show('Run settings')}><Settings2/>Run settings</button>
 <button class="item" on:click={()=>{s.pinned=!s.pinned;dirty()}}><Pin/>{s.pinned?'Unpin this project':'Pin across sections'}</button>
 <p>Pin the project to keep working on the same files as you turn the page. Opening another example explicitly will switch projects.</p>
 <div class="eyebrow">My projects</div>
 {#each ['scratch',...Object.keys(s.visited).reverse()] as key}
 <button class="item" class:current={s.key===key} on:click={()=>openProject({key,file:'',line:0,note:''})}><FolderOpen/>{projectName(key)}</button>
 {/each}
 {:else if panel==='Attempts'}
 <div class="eyebrow">{projectTitle}</div>
 {#if detail}
 <h3>{detail.title}</h3><p>{new Date(detail.time).toLocaleString('en-US')}</p>
 {#each Object.entries(detail.draft.files) as [name,source]}
 <details open={name===detail.draft.file}><summary>{name}</summary><pre>{source}</pre></details>
 {/each}
 {#if detail.draft.command}<details><summary>{detail.draft.command}</summary><pre>{detail.draft.output}</pre></details>{/if}
 <button class="cta" disabled={busy} on:click={()=>replaceDraft(detail!.draft)}>Restore attempt</button>
 <p>Your current draft will stay in the history.</p>
 {/if}
 {#each entries as row}
 <button class="item" on:click={()=>inspect(row.id)}><History/>{row.title}<div class="grow"></div><small>{new Date(row.time).toLocaleString('en-US')}</small></button>
 {:else}<p>Run the code to save your first attempt.</p>{/each}
 {#if moreHistory}<button on:click={()=>history(true)}>Show more</button>{/if}
 {:else if panel==='Run settings'}
 <div class="eyebrow">{projectTitle}</div>
 <label>Program or test arguments<input placeholder='body poem.txt' bind:value={d.args} on:input={dirty}/></label>
 <p>Separate arguments with spaces. Use quotes for a value that contains spaces.</p>
 <label class="bar"><input type="checkbox" bind:checked={d.ignoreCase} on:change={dirty}/> Set IGNORE_CASE=1 for the program</label>
 <p>Input appears below the terminal while the program runs. Use EOF to finish reading input.</p>
 <button class="cta" on:click={closePanel}>Done</button>
 {:else if panel==='Settings'}
 <div class="eyebrow">Appearance</div>
 <div class="bar themes" role="group" aria-label="Reader theme">
 {#each themes as theme}
 <button aria-pressed={s.theme===theme.id} on:click={()=>changeTheme(theme.id)}><svelte:component this={theme.icon}/>{theme.name}</button>
 {/each}
 </div>
 <div class="eyebrow">Ask Oxide</div>
 <button class="item" on:click={()=>{closePanel();chat.settings()}}><MessageCircleMore/>OpenAI key and model<div class="grow"></div><ChevronRight/></button>
 <button class="item" on:click={()=>{closePanel();chat.history()}}><History/>Chat history</button>
 <div class="eyebrow">Local toolchain</div>
 <pre class="explanation">{tool||'Checking Rust…'}</pre>
 <label>Rust bin directory<input placeholder="Automatic · Homebrew or rustup" bind:value={toolPath}/></label>
 <button class="cta" on:click={()=>{s.bin=toolPath.trim();dirty();tools()}}>Use directory</button>
 <p>Only build trusted code. Programs and Cargo build scripts run on your Mac with your user permissions. Dependencies may require a download.</p>
 <div class="eyebrow">Keyboard shortcuts</div>
 <p>⌘↵ &nbsp; Run or stop<br/>⌘K &nbsp; Contents and search<br/>⌘B &nbsp; Project files<br/>⌘S &nbsp; Save session<br/>⌘⇧F &nbsp; Format Rust<br/>⌘F &nbsp; Find in editor</p>
 <button class="item" on:click={()=>show('About')}><BookOpen/>About Oxide and the book</button>
 {:else if panel==='Dependencies'}
 <p>This project may download and compile external crates. Build scripts and programs run with your user permissions on this Mac.</p>
 <button class="cta" on:click={()=>{s.choices['trusted:'+s.key]='yes';run(confirmAction,true)}}>Trust this project and {confirmAction.toLowerCase()}</button>
 <button on:click={closePanel}>Cancel</button>
 {:else if panel==='Reset project'||panel==='Remove file'}
 <p>{confirmAction==='Reset'?'Restore all files from the original project?':'Remove '+d.file+' from this project?'} Your current draft will be saved in Attempts.</p>
 <button class="cta" on:click={executeConfirm}>{confirmAction}</button>
 <button on:click={closePanel}>Cancel</button>
 {:else if panel==='About'}
 <Brand/><h3>The Rust Programming Language</h3>
 <p>Steve Klabnik, Carol Nichols, Chris Krycho and the Rust community.</p>
 <p>English · Rust 2024 edition · {book.pages.length} sections</p>
 <p>Rendered from the original Markdown with local images, linked Cargo projects, and additional study tools. Some examples are intentionally incomplete or demonstrate errors.</p>
 <button class="item" on:click={()=>invoke('external',{url:'https://github.com/rust-lang/book/tree/'+book.revision})}>Book source · {book.revision.slice(0,9)} ↗</button>
 <details><summary>Copyright and licenses</summary><pre class="explanation">{book.license}</pre></details>
 {/if}
 </div>
</dialog>
{#if msg}<div id="toast" role="status">{msg}</div>{/if}
</div>
{/if}
