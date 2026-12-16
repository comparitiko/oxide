<script lang="ts">
 import {copyText} from './copy.js'
 import {onMount,tick} from 'svelte'
 import {invoke,Channel} from '@tauri-apps/api/core'
 import {getCurrentWindow} from '@tauri-apps/api/window'
 import {listen} from '@tauri-apps/api/event'
 import {FolderOpen,FileCode2,Plus,Power,Save,PanelLeft,BookOpen,History,Columns2,AlignLeft,CodeXml,CheckCheck,Bookmark,ChevronLeft,ChevronRight,ChevronDown,Check,Settings2,Lightbulb,RotateCcw,Play,Square,Undo2,Redo2,Scissors,Copy,ClipboardPaste,Pencil,FilePlus2,FolderPlus,Trash2,X,Terminal,NotebookPen,Send,Search,Download,ArrowRight,ArrowLeft,TriangleAlert,SquareCheck,Sun,Moon,Monitor,MessageCircleMore} from 'lucide-svelte'
 import Brand from './Brand.svelte'
 import Chat from './Chat.svelte'
 import {bookPositions,chatPreferences,type ChatPreferences} from './chat'
 import Explorer from './Explorer.svelte'
 import {practiceFiles} from './practice.js'
 import {guest,join,parent,pasteFolder,remapClip,type BatchResult,type FileClip,type FileTarget} from './workspace'
 import Linux from './Linux.svelte'
 import Editor from './Editor.svelte'
 import {SaveChecks,combine,emptyCheck,issuePath,visibleCheck,type CheckResult,type CheckState} from './checks'
 import {idle,type Analysis} from './analyzer'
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
 let dialog:HTMLDialogElement, panel='', menu='', msg='', search='', filter='All',  detail:Attempt|null=null
 let tool='', tab='Shell', entries:Entry[]=[], moreHistory=false, line=1,col=1, revision=0
 let busy=false, switching=false, active=false, input='', closing=false, restoring=false, eof=false
 let stored='Saved', debounce=0, toastTimer=0, pending=Promise.resolve(), explanation='', selected:Issue|undefined
 let searchIndex:string[]=[],backstack:string[]=[],confirmAction=''
 let activePath='',baseline='',conflict='',copyPath='',generation=0
 let linux:Linux,vmState:'off'|'starting'|'live'|'closed'|'stopping'='off'
 let consoleOpen=false,explorerOpen=false,desk:HTMLElement
 let paths:string[]=[''],untitled=fresh(scratch),saveName='',saveError='',savingFile=false
 let analysis:Analysis=idle
 let report:CheckState=emptyCheck,afterRun=false
 const checks=new SaveChecks(value=>report=value,
   async(file,token,trusted)=>{
     const check=(trusted:boolean)=>invoke<CheckResult|null>('check_on_save',{file,token,trusted})
     const result=await check(trusted)
     if(result?.needsTrust&&result.root&&s.choices['checkRoot:'+result.root]&&checks.current(token))return check(true)
     return result
   },
   ()=>{void invoke('cancel_check').catch(()=>{})})
 $: checked=visibleCheck(report,activePath)
 $: combined=combine(checked,activePath,d.files[d.file],analysis.items)
 $: errors=combined.errors
 $: warnings=combined.warnings
 $: if(vmState==='stopping'||vmState==='off')checks.clear()
 function checkSaved(explicit=false){
   if(!activePath||closing||conflict||baseline!==d.files[d.file])return
   if(busy){afterRun=true;return}
   checks.schedule(activePath,!!s.choices['trusted:'+s.key],explicit?0:450)
 }
 function trustCheck(){
   if(checked.root)s.choices['checkRoot:'+checked.root]='yes'
   s.choices['trusted:'+s.key]='yes';dirty();checkSaved(true)
 }
 async function locateCheck(item:Issue){
   const path=issuePath(checked,item)
   if(!path||!item.span)return
   if(path!==activePath)await selectFile(path)
   if(path===activePath)editor.focus(item.span.line_start,item.span.column_start)
 }
 function showAnalysis(){
   consoleOpen=true;tab='Analysis'
 }
 let context:FileTarget|null=null,clip:FileClip|null=null
 let contextButton:HTMLElement
 $: if(vmState==='stopping'||vmState==='off')clip=null
 let contextItems:FileTarget[]=[],deleteItems:FileTarget[]=[]
 let deleteError='',deleting=false
 function itemLabel(items:FileTarget[]){
   return items.length===1?items[0].path.split('/').pop():items.length+' items'
 }
 async function clipboardAction(op:'cut'|'copy'|'paste',target:FileTarget|null=context,items=contextItems){
   if(!target||busy||switching||panel||deleting)return
   if(context)contextButton?.focus({preventScroll:true})
   context=null
   if(op!=='paste'){
     if(!items.length)return
     clip={mode:op,items}
     notify((op==='cut'?'Cut ':'Copied ')+itemLabel(items))
     return
   }
   const item=clip,folder=pasteFolder(item,target)
   if(!item||folder===null)return
   explorerOpen=true
   await tick()
   await transfer(item,folder)
 }
 async function transfer(item:FileClip,folder:string){
   if(busy||switching||deleting)return
   const pasted=item===clip
   switching=true
   try{
     if(!await persist())return
     const {done,error}=await guest<BatchResult>('batch','',{operation:item.mode,items:item.items,folder})
     if(item.mode==='cut'){
       for(const entry of done)changed(entry.source,entry.target)
       if(pasted){
         const remaining=item.items.filter(i=>!done.some(d=>d.source===i.path))
         clip=error&&remaining.length?{...item,items:remaining}:null
       }
     }
     await explorer?.showResults(folder,done.map(i=>i.target))
     if(error)notify(done.length+' completed. '+error)
     else notify((item.mode==='copy'?'Copied ':'Moved ')+(done.length===1?done[0].target:done.length+' items'))
   }catch(e){notify(e)}finally{
     switching=false
     await tick()
     explorer?.focusFolder(folder)
   }
 }
 let menuX=0,menuY=0,fileActions:HTMLDivElement
 async function fileMenu(event:MouseEvent,path:string,directory=false){
   if(!path&&!directory)return
   event.preventDefault()
   if(busy||switching||panel)return
   context={path,directory};menu=''
   contextButton=event.currentTarget as HTMLElement
   contextItems=contextButton.closest('.sidebar')?explorer.group(context):[context]
   const rect=contextButton.getBoundingClientRect()
   menuX=event.clientX||rect.left;menuY=event.clientY||rect.bottom
   await tick()
   if(!fileActions)return
   menuX=Math.max(6,Math.min(menuX,window.innerWidth-fileActions.offsetWidth-6))
   menuY=Math.max(6,Math.min(menuY,window.innerHeight-fileActions.offsetHeight-6))
   fileActions.querySelector('button')?.focus()
 }
 async function fileAction(op:'rename'|'write'|'mkdir'){
   if(!context||busy||switching)return
   const {path,directory}=context
   context=null
   explorerOpen=true
   await tick()
   await explorer?.begin(op,path,false,directory)
 }
 function askDelete(items:FileTarget[]){
   if(!items.length||busy||switching||deleting)return
   deleteItems=items;deleteError='';context=null
   void show(items.length>1?'Delete items':items[0].directory?'Delete folder':'Delete file')
 }
 async function deleteEntry(){
   if(deleting||busy||switching||!deleteItems.length)return
   deleting=true
   try{
     if(!await persist()){deleteError='Resolve unsaved changes before deleting.';return}
     const {done,error}=await guest<BatchResult>('batch','',{operation:'delete',items:deleteItems})
     for(const entry of done)changed(entry.source,'')
     deleteItems=deleteItems.filter(i=>!done.some(d=>d.source===i.path))
     await explorer?.refresh()
     if(error){deleteError=error;return}
     if(panel.startsWith('Delete '))closePanel()
     explorerOpen=true
     deleting=false
     await tick()
     explorer?.focusFolder(parent(done[0]?.source??''))
     notify('Deleted · ⌘Z to undo')
   }catch(e){deleteError=String(e)}finally{deleting=false}
 }
 async function explorerHistory(redo:boolean){
   if(busy||switching||deleting||panel||closing||explorer?.editing())return
   const op=redo?'redo':'undo'
   context=null
   switching=true
   let focus=''
   try{
     if(!await persist())return
     const {done,label}=await guest<BatchResult & {label:string}>(op,'')
     if(!done.length){notify('Nothing to '+op);return}
     for(const {source,target} of done)if(source)changed(source,target)
     const restored=done.map(row=>row.target).filter(Boolean)
     focus=parent(restored[0]||done[0].source)
     explorerOpen=true
     await tick()
     await explorer?.showResults(focus,restored)
     notify((redo?'Redid ':'Undid ')+label+(done.length>1?' · '+done.length+' items':''))
   }catch(e){notify(e)}finally{
     switching=false
     await tick()
     explorer?.focusFolder(focus)
   }
 }
 let explorer:Explorer
 let tabKeys=new Map<string,string>()
 const bookFolder=(key:string)=>'practice/'+key
 function setUntitled(){
   activePath='';baseline='';conflict='';generation++
   s.key='untitled';d=untitled;analysis=idle;revision++
   if(!paths.includes(''))paths=['',...paths]
 }
 function changed(from:string,to:string){
   checks.clear()
   clip=remapClip(clip,from,to)
   explorer?.remap(from,to)
   const affected=(path:string)=>path===from||path.startsWith(from+'/')
   const rename=(path:string)=>affected(path)?to+path.slice(from.length):path
   paths=paths.filter(path=>to||!affected(path)).map(rename)
   for(const path of tabKeys.keys())if(affected(path))tabKeys.delete(path)
   if(!affected(activePath))return
   if(!to){setUntitled();dirty();return}
   activePath=rename(activePath)
   s.key='vm:'+activePath
   const content=d.files[d.file],position=d.positions[d.file]
   d=fresh({[activePath]:content},activePath)
   if(position)d.positions[activePath]=position
   generation++;revision++;dirty()
 }
 async function newBuffer(){
   if(busy||switching||!await persist())return
   if(!activePath&&d.files[d.file]){await saveCurrent();return}
   setUntitled();dirty();await tick();editor.focus()
 }
 async function selectFile(path:string){
   if(path===activePath){if(desk.clientWidth<600)explorerOpen=false;editor.focus();return}
   if(!path){await newBuffer();return}
   await openFile(path,tabKeys.get(path))
   if(desk.clientWidth<600)explorerOpen=false
 }
 async function closeFile(path:string){
   if(busy||switching)return
   if(!path&&untitled.files[untitled.file]){
     if(activePath)await newBuffer()
     await saveCurrent();return
   }
   if(path===activePath){
     const other=paths.find(p=>p!==path)
     if(other===undefined){
       if(!await persist())return
       setUntitled()
     }else await selectFile(other)
     if(path===activePath)return
   }
   paths=paths.filter(p=>p!==path)
   await tick();editor.focus()
 }
 async function saveCurrent(){
   if(activePath){if(await persist())checkSaved(true);return}
   saveName='main.rs';saveError=''
   await show('Save file')
   dialog.querySelector('input')?.select()
 }
 async function saveUntitled(){
   if(savingFile||!saveName)return
   savingFile=true;saveError=''
   try{
     if(!await persist())return
     const path=saveName
     await guest('write',path,{text:d.files[d.file]})
     paths=paths.filter(p=>p!=='')
     if(!paths.includes(path))paths=[...paths,path]
     activePath=path;baseline=d.files[d.file];generation++
     const pos=d.positions[d.file]
     s.key='vm:'+path;d=fresh({[path]:baseline},path)
     if(pos)d.positions[path]=pos
     revision++
     untitled=fresh(scratch)
     await invoke('save',{session:JSON.stringify(s),project:'untitled',draft:JSON.stringify(untitled),attempt:null})
     closePanel();dirty();checkSaved(true);await tick();editor.focus()
   }catch(e){saveError=String(e)}finally{savingFile=false}
 }
 function toggleExplorer(){
   if(s.mode==='read'){changeMode('both');explorerOpen=true}
   else explorerOpen=!explorerOpen
 }
 async function resetLinux(){
   if(busy||!await persist())return
   closePanel()
   if(await linux.stop(true)){
     paths=[''];tabKeys.clear();setUntitled();dirty()
     await linux.start()
   }
 }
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
   if(key.startsWith('vm:'))return key.slice(3)
   if(key==='untitled')return 'Untitled-1.rs'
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
 $: if(loaded&&paths.includes(activePath))tick().then(()=>desk?.querySelector('.filetab.current')?.scrollIntoView({block:'nearest',inline:'nearest'}))
 function updateButtons(p:Page,key:string){
   tick().then(()=>article?.querySelectorAll<HTMLButtonElement>('[data-example]').forEach((el,i)=>{
     el.textContent=p.examples[i]?.key===key?'Go to practice →':'Practice →'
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
   const path=activePath,version=generation,content=d.files[d.file]
   const payload={session:JSON.stringify(s),project:activePath&&!s.key.startsWith('vm:')?'practice:'+s.key:s.key,draft:JSON.stringify(d),attempt:attempt?JSON.stringify(attempt):null}
   stored='Saving…'
   let ok=true
   const task=pending.then(async()=>{
     if(path&&generation===version&&content!==baseline){
       try{await guest('write',path,{text:content,previous:baseline})}
       catch(e){conflict=String(e);throw e}
       if(generation===version){baseline=content;conflict='';if(!busy||d.stale)checkSaved()}
     }
     await invoke<void>('save',payload)
   }).catch(e=>{stored='Save failed';ok=false;notify('Save failed. '+e)})
   pending=task
   await task
   if(ok&&pending===task)stored=!activePath&&d.files[d.file]?'Draft saved':'Saved'
   return ok
 }
 async function load<T>(id:string,fallback:T):Promise<T>{
   const value=await invoke<string|null>('load_item',{id})
   return value?JSON.parse(value):fallback
 }
 async function tools(){
   try{tool=await invoke('tool_info')}catch(e){tool=String(e)}
 }
 async function quit(){
   if(closing)return
   closing=true;checks.clear()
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
     positions=bookPositions(book.pages)
     searchIndex=book.pages.map(p=>(p.num+' '+p.title+' '+p.html.replace(/<[^>]+>/g,' ')).replace(/\s+/g,' ').toLowerCase())
     if(!book.pages.some(p=>p.id===s.page))s.page=book.pages[0].id
     untitled=await load('untitled',fresh(scratch))
     setUntitled()
     loaded=true;restoring=true
     await tick()
     restorePosition()
     unlisten=await listen('before-quit',quit)
     const win=getCurrentWindow()
     const updateChrome=async()=>{fullscreen=await win.isFullscreen()}
     unresize=await win.onResized(updateChrome)
     await updateChrome()
     await invoke('ready')
     if(s.mode!=='read')editor.focus()
     void linux.start()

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
   dirty()
 }
 function changeMode(mode:string){remember();s.mode=mode;dirty();if(mode!=='code')tick().then(()=>restorePosition())}
 async function bookClick(e:MouseEvent){
   const t=e.target as Element
   const button=t.closest('button')
   if(button?.dataset.example!=null)await openProject(page.examples[Number(button.dataset.example)])
   if(button?.dataset.copy){
     const sample=button.closest('.sample')!
     const code=copyText(sample.querySelector('pre')!.textContent||'',sample.querySelector('.filename')?.textContent||'')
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
 async function openFile(path:string,bookKey='',lineNumber=0,discard=false){
   if(busy||switching)return
   switching=true
   try{
     if(!discard&&!await persist())return
     await pending
     const text=await guest<string>('read',path)
     const key=bookKey||'vm:'+path
     const name=bookKey?path.slice(bookFolder(key).length+1):path
     const initialFiles=bookKey?practiceFiles(book,bookKey):{[name]:text}
     const next=await load(bookKey?'practice:'+key:key,fresh(initialFiles,name))
     if(!discard&&activePath&&d.files[d.file]!==baseline){notify('Finish editing before switching files.');return}
     if(next.command&&next.files[name]!==text)next.stale=true
     if(next.status==='Running')next.status='Interrupted'
     next.file=name;next.files[name]=text
     s.key=key;d=next;analysis=idle;generation++;revision++;baseline=text;activePath=path;conflict='';copyPath=''
     if(s.mode==='read')s.mode='both'
     if(bookKey)tabKeys.set(path,bookKey)
     if(!paths.includes(path))paths=[...paths,path]
     if(tab==='Attempts')void history()
     input='';selected=undefined
     closePanel();dirty();await tick();editor.focus(lineNumber)
   }catch(e){notify(e)}finally{switching=false}
 }
 async function openProject(ex:Example){
   if(busy||switching)return
   try{
     if(!await persist())return
     const files=practiceFiles(book,ex.key)
     notify('Opening project in Debian…')
     await guest('seed',bookFolder(ex.key),{files})
     msg=''
     s.visited[ex.key]??=s.page
     s.choices[s.page]=ex.key
     await openFile(join(bookFolder(ex.key),ex.file),ex.key)
   }catch(e){notify(e)}
 }
 function hidePanel(){
   consoleOpen=false;editor.focus()
   if(tab==='Shell')void refreshEditor()
 }
 async function refreshEditor(){
   if(!activePath||switching||busy||conflict||baseline!==d.files[d.file]||vmState!=='live')return
   const version=generation,previous=baseline
   try{
     const content=await guest<string>('read',activePath)
     if(version!==generation||previous!==baseline||d.files[d.file]!==previous||content===previous)return
     baseline=content;d.files[d.file]=content;d.stale=!!d.command;checkSaved()
     revision++;dirty();await tick();editor.focus()
   }catch(e){if(version===generation)notify(e)}
 }
 async function shell(toggle=true){
   if(s.mode==='read')changeMode('both')
   if(toggle&&consoleOpen&&tab==='Shell'){
     hidePanel();return
   }
   consoleOpen=true;tab='Shell';await tick();await linux.start()
 }
 async function reload(discard=false){
   if(!activePath)return
   await openFile(activePath,s.key.startsWith('vm:')?'':s.key,0,discard)
 }
 async function saveCopy(){
   try{
     const path=copyPath
     await guest('write',path,{text:d.files[d.file]})
     await openFile(path,'',0,true)
     if(activePath===path)checkSaved()
   }catch(e){notify(e)}
 }
 function edit(text:string){
    checks.clear()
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
   menu='';panel=name;detail=null
   if(name==='Contents'){search='';filter='All'}
   if(name==='Settings')tool=''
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
 async function exportBook(){
   try{
     if(!await persist())return
     const files:Record<string,string>={}
     for(const name of Object.keys(book.projects[s.key])){
       files[name]=await guest<string>('read',join(bookFolder(s.key),name))
     }
     if(await invoke('export_project',{files})){closePanel();notify('Project exported')}
   }catch(e){notify(e)}
 }
 async function history(append=false){
   const rows=await invoke<Entry[]>('attempts',{project:activePath&&!s.key.startsWith('vm:')?'practice:'+s.key:s.key,offset:append?entries.length:0})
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
   if(!activePath)return notify('Open the file in Linux first.')
   if(!(d.file in next.files))return notify('Open the matching file to restore this attempt.')
   editor.replace(next.files[d.file]);closePanel();await persist()
 }
 async function hints(problem?:Issue){
    selected=problem;explanation=''
    await show(problem?'Explain error':'Hints')
    if(problem?.code){
      explanation=await invoke<string>('rust_help',{code:problem.code}).catch(()=> '')
    }
 }
 async function locate(item:Issue){
   const span=item.span
   if(!span)return
   if(s.key.startsWith('vm:')){
     const folder=await guest<string>('project',activePath).catch(()=>null)
     if(!folder)return
     const root='/home/oxide/workspace/'
     const path=(span.file_name.startsWith('/')?span.file_name:folder+'/'+span.file_name)
     if(!path.startsWith(root))return
     const relative=path.slice(root.length)
     if(relative!==activePath)await openFile(relative)
     if(activePath===relative){closePanel();await tick();editor.focus(span.line_start,span.column_start)}
     return
   }
   const name=Object.keys(d.files).find(f=>span.file_name===f||span.file_name.endsWith('/'+f))
   if(!name)return
   if(name!==d.file)await openFile(join(bookFolder(s.key),name),s.key)
   closePanel();if(s.mode==='read')s.mode='both'
   await tick();editor.focus(span.line_start,span.column_start)
 }
 async function control(action:string,text=''){await invoke('control',{action,text}).catch(notify)}
 function sendInput(){void control('input',input);d.output+=input+'\n';input='';scrollEnd()}
 function scrollEnd(){tick().then(()=>{if(terminal)terminal.scrollTop=terminal.scrollHeight})}
 async function run(label:string,approved=false){
   menu=''
   if(busy||switching)return
   if(!activePath&&label!=='Format'){await saveCurrent();return}
   if(s.mode==='read')s.mode='both'
   if(label==='Format'){
     if(!d.file.endsWith('.rs'))return notify('Open a Rust source file to format it.')
     const original=d.files[d.file],target=d.file,id=generation
     try{
       const formatted=await invoke<string>('format_source',{text:original})
       if(id===generation&&target===d.file&&d.files[target]===original){editor.replace(formatted);notify('Formatted with rustfmt')}
     }catch(e){notify(e)}
     return
   }
   const thirdParty=Object.entries(d.files).some(([p,v])=>p.endsWith('Cargo.toml')&&/\[.*dependencies.*\]\s*[^\s#\[]/.test(v))
   if(!approved&&thirdParty&&!s.choices['trusted:'+s.key]){
     confirmAction=label;await show('Dependencies');return
   }
   closePanel()
   checks.clear();afterRun=false
   consoleOpen=true;tab='Output';busy=true;active=false;eof=false;input=''
   stopWait=new Promise(resolve=>runEnded=resolve)
   const op=label.toLowerCase(),time=Date.now()
   d.stale=false;d.issues=[];d.status='Running';d.output='';d.command='cargo '+op+((op==='run'||op==='test')&&d.args?' -- '+d.args:'')
   const saved=clone(d)
   if(!await persist()){busy=false;d.status='Save failed';runEnded();return}
   try{
     if(await guest<string>('read',activePath)!==saved.files[saved.file]){
       throw new Error('The active file changed in Linux. Reload it before running.')
     }
   }catch(e){busy=false;d.status='Stopped';runEnded();notify(e);return}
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
     if(afterRun)checkSaved()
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
     await invoke('execute_project',{req:{file:activePath,operation:op,arguments:saved.args,ignore_case:saved.ignoreCase},events})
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
   if(context&&e.key==='Escape'){context=null;contextButton?.focus();return}
   const target=e.target as Element
   if(!panel&&(context||target?.closest('.sidebar'))&&!target?.closest('input,textarea,[contenteditable]')&&
      (e.metaKey||e.ctrlKey)&&!e.altKey&&e.key.toLowerCase()==='z'){
     e.preventDefault()
     if(!e.repeat)void explorerHistory(e.shiftKey)
     return
   }
   const row=target?.closest<HTMLElement>('.sidebar [data-entry]')
   const entry=context??(row?{path:row.dataset.entry!,directory:row.dataset.directory==='true'}:null)
   if(entry&&!panel){
     if(e.key==='Escape'){clip=null;explorer?.clearSelection();return}
     if(!context&&(e.metaKey||e.ctrlKey)&&e.key.toLowerCase()==='a'){
       e.preventDefault();explorer?.selectAll();return
     }
     if(e.key==='Delete'||(e.metaKey&&e.key==='Backspace')){
       e.preventDefault()
       if(!e.repeat)askDelete(context?contextItems:explorer.keyboardGroup())
       return
     }
     if((e.metaKey||e.ctrlKey)&&!e.altKey&&!e.shiftKey){
       const key=e.key.toLowerCase()
       const op=key==='x'?'cut':key==='c'?'copy':key==='v'?'paste':null
       if(op){
         e.preventDefault()
         if(!e.repeat)void clipboardAction(op,entry,context?contextItems:explorer.keyboardGroup())
         return
       }
     }
   }
   if((e.target as Element)?.closest('#chat,.chat-dialog')||panel)return
   if(e.ctrlKey&&e.code==='Backquote'){e.preventDefault();void shell();return}
   if(e.metaKey&&e.key==='b'){e.preventDefault();toggleExplorer();return}
   if(e.metaKey&&e.key==='j'){e.preventDefault();if(consoleOpen)hidePanel();else void shell();return}
   if((e.target as Element)?.closest('#linux'))return
   if(e.key==='Escape'){menu='';return}
   if(e.metaKey&&e.key==='n'){e.preventDefault();void newBuffer();return}
   if((e.metaKey||e.ctrlKey)&&e.key==='Enter'){e.preventDefault();if(busy)void control('stop');else void run('Run')}
   if(e.metaKey&&e.key==='s'){e.preventDefault();void saveCurrent()}
   if(e.metaKey&&e.key==='k'){e.preventDefault();void show('Contents')}
   if(e.metaKey&&e.shiftKey&&e.key.toLowerCase()==='f'){e.preventDefault();void run('Format')}
 }
</script>
<svelte:window on:resize={()=>{context=null;measure()}} on:blur={()=>context=null} on:keydown={shortcuts} on:pointerdown={e=>{if(!(e.target as Element).closest('.popup'))menu='';if(!(e.target as Element).closest('.file-menu'))context=null}}/>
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
 <button class:fail={stored==='Save failed'} id="session" title="Save now · ⌘S" on:click={()=>saveCurrent()}>{#if stored==='Save failed'}<TriangleAlert/>{:else}<CheckCheck/>{/if}<span>{stored}</span></button>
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
<section id="desk" bind:this={desk} aria-label="Code workspace">
 <div class="workbench">
 {#if explorerOpen}
 <aside class="sidebar" aria-label="Explorer">
 <Explorer bind:this={explorer} reconnect={vmState==='closed'?()=>shell(false):undefined} {clip} {transfer} {fileMenu} {askDelete} active={activePath} open={selectFile} {changed} beforeChange={()=>persist()} disabled={busy||switching||deleting} online={vmState==='live'||vmState==='closed'}/>
 </aside>
 {/if}
 <div class="codearea">
 {#if conflict}
 <div class="conflict" role="alert">{conflict}
 <button on:click={()=>reload(true)}>Discard edits and reload</button>
 <input placeholder="New path in workspace" bind:value={copyPath}/><button disabled={!copyPath} on:click={saveCopy}>Save copy</button></div>
 {/if}
 <div id="files" class="bar">
 <button class="browse" aria-pressed={explorerOpen} title="Files · ⌘B" on:click={toggleExplorer}><FolderOpen/></button>
 <div class="filetabs">
 {#each paths as path (path)}
 <div class="filetab" class:current={path===activePath}>
 <button class="picktab" on:contextmenu={e=>fileMenu(e,path)} title={path||'Untitled-1.rs'} aria-pressed={path===activePath} on:click={()=>selectFile(path)}>
 <FileCode2/><span>{path?path.split('/').pop():'Untitled-1.rs'}</span>
 </button>
 {#if path||paths.length>1}<button class="closefile" title={'Close '+(path||'untitled file')} on:click={()=>closeFile(path)}><X/></button>{/if}
 </div>
 {/each}
 </div>
 <button title="New file · ⌘N" disabled={busy} on:click={newBuffer}><Plus/></button>
 <div class="grow"></div>
 <button title="Save file · ⌘S" on:click={saveCurrent}><Save/></button>

 <div class="popup">
 <div id="actions" class="bar">
 {#if busy}<button on:click={()=>control('stop')}><Square/>Stop</button>
 {:else}<button id="run" on:click={()=>run('Run')}><Play/><span>Run</span></button>
 <button id="more" title="Run options" on:click={()=>menu=menu==='run'?'':'run'}><ChevronDown/></button>{/if}
 </div>
 {#if menu==='run'}<div class="pop right-menu">
 {#each operations as label}<button on:click={()=>run(label)}>{label}<small>{label==='Format'?'rustfmt':'cargo '+label.toLowerCase()}</small></button>{/each}
 <button on:click={()=>{menu='';editor.find()}}><Search/>Find in file</button>
 <button on:click={()=>show('Run settings')}><Settings2/> Run settings</button>
 <button disabled={!activePath||busy} on:click={()=>{menu='';reload()}}><RotateCcw/>Reload from Linux</button>
 <button on:click={()=>{menu='';hints()}}><Lightbulb/>Hints</button>
 {#if activePath&&!s.key.startsWith('vm:')}<button on:click={()=>{menu='';exportBook()}}><Download/>Export listing to Mac…</button>{/if}
 </div>{/if}
 </div>
 </div>
 {#if activePath.includes('/')}<div class="crumbs bar"><button on:click={toggleExplorer}>workspace</button><ChevronRight/><span>{activePath}</span></div>{/if}
 {#key s.key+':'+d.file+':'+revision}
 <Editor bind:this={editor} path={activePath} online={vmState==='live'||vmState==='closed'} bind:analysis file={d.file} text={d.files[d.file]} pos={d.positions[d.file]} issues={checked.file?combined.local:d.stale?[]:d.issues} change={edit} {move}/>
 {/key}
 <button id="height" hidden={!consoleOpen} aria-label="Resize terminal" on:pointerdown={e=>drag(e,true)} on:dblclick={()=>{s.height=41;dirty()}} on:keydown={e=>{if(e.key.startsWith('Arrow')){s.height=Math.min(68,Math.max(20,s.height+(e.key==='ArrowUp'?3:-3)));dirty()}}}></button>
 <div id="terminal" hidden={!consoleOpen}>
 <div id="tabs" class="bar">
 <button aria-pressed={tab==='Shell'} on:click={()=>shell(false)}>Terminal</button>
 <button aria-pressed={tab==='Output'} on:click={()=>{tab='Output';scrollEnd()}}>Output{#if d.issues.length} ({d.issues.length}){/if}</button>
 <button aria-pressed={tab==='Analysis'} on:click={showAnalysis}>Issues{#if combined.count} ({combined.count}){/if}</button>
 <button class="history-tab" aria-pressed={tab==='Attempts'} on:click={()=>{tab='Attempts';history()}}>Attempts</button>
 <div class="grow"></div>
 {#if tab==='Shell'}
 <small>Bash</small>
 <button title="Shut down Linux" disabled={busy||vmState==='off'||vmState==='starting'||vmState==='stopping'} on:click={()=>linux.stop()}><Power/></button>
 <button title="Reset Linux" disabled={busy||vmState==='starting'||vmState==='stopping'} on:click={()=>show('Reset Linux')}><RotateCcw/></button>
 {:else if tab==='Output'}
 <small class:ok={!d.stale&&d.status==='Success'} class:err={!d.stale&&d.status==='Failed'}>{d.stale?'Edited':d.status}</small>
 <button title="Run settings" on:click={()=>show('Run settings')}><Settings2/></button>
 <button id="clear" disabled={busy} title="Clear output" on:click={()=>{d.output='';d.issues=[];d.command='';d.status='';d.stale=false;dirty()}}><Trash2/></button>
 {/if}
 <button title="Close panel · ⌘J" on:click={hidePanel}><X/></button>
 </div>
 <div id="linux" hidden={tab!=='Shell'}>
 <Linux bind:this={linux} bind:state={vmState}/>
 </div>
 <div id="output" hidden={tab==='Shell'} bind:this={terminal}>
 {#if tab==='Output'}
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
 {:else if tab==='Analysis'}
 {#if checked.file}
 <div class="analysis-title bar"><strong>cargo check</strong>
 {#if checked.running}<small>Checking…</small>{:else if checked.needsTrust}
 <button class="hint" on:click={trustCheck}>Trust and check on save</button>
 {:else if !checked.failure&&!combined.issues.length}<small class="ok">No issues</small>{/if}
 </div>
 {#if checked.needsTrust}<p class="analysis-note">Dependencies may download and run build scripts inside Debian.</p>{/if}
 {#if checked.failure}<pre class="err">{checked.failure}</pre>{/if}
 {#each combined.issues as diagnostic}
 <button class="live-issue" on:click={()=>locateCheck(diagnostic)}>
 <span class:err={diagnostic.level==='error'}>{diagnostic.code||diagnostic.level}{#if diagnostic.span} · {diagnostic.span.file_name}:{diagnostic.span.line_start}:{diagnostic.span.column_start}{/if}</span>
 {diagnostic.summary}</button>
 {/each}
 {/if}
 <div class="analysis-title bar"><strong>rust-analyzer</strong><div class="grow"></div>
 <button disabled={!d.file.endsWith('.rs')||vmState!=='live'||analysis.state==='starting'} on:click={()=>editor.retry()}><RotateCcw/>Restart</button></div>
 <p class="analysis-note">{d.file.endsWith('.rs')?analysis.detail:'Open a Rust file to see live diagnostics.'}</p>
 {#each combined.live as diagnostic}
 <button class="live-issue" on:click={()=>editor.jump(diagnostic.from)}>
 <span class:err={diagnostic.severity==='error'}>{diagnostic.source} · Ln {d.files[d.file].slice(0,diagnostic.from).split('\n').length}</span>
 {diagnostic.message}</button>
 {:else}
 {#if !combined.count&&!checked.file&&analysis.state==='ready'&&d.file.endsWith('.rs')}<p class="analysis-note">No issues reported in this file.</p>{/if}
 {/each}
 {:else if tab==='Attempts'}
 {#if !entries.length}<p class="dim">Run this project to see your attempts here.</p>{/if}
 {#each entries as row}<button class="attempt" on:click={()=>inspect(row.id)}>{row.title}<small>{new Date(row.time).toLocaleString('en-US')}</small><ChevronRight/></button>{/each}
 {#if moreHistory}<button on:click={()=>history(true)}>Show more</button>{/if}
 {/if}
 </div>
 {#if active&&!eof&&tab==='Output'}
 <form class="stdin bar" on:submit|preventDefault={sendInput}>
 <span>❯</span><input bind:this={inputBox} bind:value={input} placeholder="Send input to the program…" aria-label="Program input" autocomplete="off"/>
 <button type="submit" title="Send input"><Send/></button><button type="button" on:click={()=>{eof=true;control('eof')}}>EOF</button>
 </form>
 {/if}
 </div>
 </div>
 </div>
 <div id="status" class="bar">
 {#if d.file.endsWith('.rs')||checked.file}
 <button class="analysis-state" title={checked.failure||'rust-analyzer · '+analysis.detail} aria-pressed={consoleOpen&&tab==='Analysis'} on:click={showAnalysis}>
 <span class="dot" class:live={analysis.state==='ready'&&!errors&&!warnings} class:problem={errors||checked.failure||analysis.state==='error'}></span>
 {#if checked.running}Checking…{:else if checked.needsTrust}Trust project…{:else if errors||warnings}
 {errors?errors+' error'+(errors===1?'':''):''} {warnings?warnings+' warning'+(warnings===1?'':''):''}
 {:else if checked.failure}Check unavailable{:else if checked.file}Checked{:else if analysis.state==='error'}Analyzer offline{:else if analysis.state!=='ready'}Starting analysis…{:else}Rust analysis{/if}
 </button>
 {/if}
 <div class="grow"></div><span class="position">Ln {line}, Col {col}</span>
 <button title="Toggle terminal · Ctrl + `" aria-pressed={consoleOpen&&tab==='Shell'} on:click={()=>shell()}><Terminal/>{vmState==='closed'?'Reconnect':'Terminal'}</button>
 </div>
</section>
</main>
<Chat bind:this={chat} {page} {d} {article} prefs={s.chat} onSettings={settingsChanged} {navigate} {notify} {useSnippet} blocked={busy||switching||closing} />
{#if context}
 <div class="file-menu" bind:this={fileActions} style:left={menuX+'px'} style:top={menuY+'px'}
   on:focusout={e=>{if(e.relatedTarget&&!fileActions.contains(e.relatedTarget as Node))context=null}}>
 {#if contextItems.length>1}<small>{contextItems.length} items selected</small>{/if}
 {#if context.directory&&contextItems.length<=1&&(!context.path||contextItems[0]?.path===context.path)}
 <button on:click={()=>fileAction('write')}><FilePlus2/>New file…</button>
 <button on:click={()=>fileAction('mkdir')}><FolderPlus/>New folder…</button>
 {/if}
 {#if context.path}
 <button on:click={()=>clipboardAction('cut')}><Scissors/>Cut <kbd>⌘X</kbd></button>
 <button on:click={()=>clipboardAction('copy')}><Copy/>Copy <kbd>⌘C</kbd></button>
 {/if}
 <button disabled={pasteFolder(clip,context)===null} on:click={()=>clipboardAction('paste')}><ClipboardPaste/>Paste <kbd>⌘V</kbd></button>
 {#if context.path}
 {#if contextItems.length===1&&contextItems[0].path===context.path}
 <button on:click={()=>fileAction('rename')}><Pencil/>Rename {contextItems[0].directory?'folder':'file'}…</button>
 {/if}
 <button class="remove" on:click={()=>askDelete(contextItems)}><Trash2/>Delete {contextItems.length>1?contextItems.length+' items':contextItems[0]?.directory?'folder':'file'}… <kbd>⌘⌫</kbd></button>
 {/if}
 <hr/>
 <button on:click={()=>explorerHistory(false)}><Undo2/>Undo in Files <kbd>⌘Z</kbd></button>
 <button on:click={()=>explorerHistory(true)}><Redo2/>Redo in Files <kbd>⇧⌘Z</kbd></button>
 </div>
{/if}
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
 {:else if panel==='Delete file'||panel==='Delete folder'||panel==='Delete items'}
 <p>Delete {deleteItems.length===1?'this item':deleteItems.length+' items'} from Linux? {deleteItems.some(i=>i.directory)?'All files and subfolders inside the selected folders will be deleted. ':''}You can undo this in Files with ⌘Z.</p>
 <ul class="delete-name">{#each deleteItems as item}<li>{item.path}{item.directory?'/':''}</li>{/each}</ul>
 {#if deleteError}<p role="alert">{deleteError}</p>{/if}
 <button disabled={deleting} on:click={closePanel}>Cancel</button>
 <button class="cta" disabled={deleting} on:click={deleteEntry}><Trash2/>{panel}</button>
 {:else if panel==='Save file'}
 <form on:submit|preventDefault={saveUntitled}>
 <label>Path in ~/workspace<input required placeholder="src/main.rs" bind:value={saveName}/></label>
 <p>New folders are created in Debian. Existing files are kept intact.</p>
 {#if saveError}<p role="alert">{saveError}</p>{/if}
 <button class="cta" disabled={savingFile}>Save file</button>
 <button type="button" disabled={savingFile} on:click={closePanel}>Cancel</button>
 </form>
 {:else if panel==='Reset Linux'}
 <p>Erase all Linux files and installed packages? This cannot be undone.</p>
 <button class="cta" on:click={resetLinux}>Erase Linux</button>
 <button on:click={closePanel}>Cancel</button>
 {:else if panel==='Attempts'}
 <div class="eyebrow">{projectTitle}</div>
 {#if detail}
 <h3>{detail.title}</h3><p>{new Date(detail.time).toLocaleString('en-US')}</p>
 {#each Object.entries(detail.draft.files) as [name,source]}
 <details open={name===detail.draft.file}><summary>{name}</summary><pre>{source}</pre></details>
 {/each}
 {#if detail.draft.command}<details><summary>{detail.draft.command}</summary><pre>{detail.draft.output}</pre></details>{/if}
 <button class="cta" disabled={busy} on:click={()=>replaceDraft(detail!.draft)}>Restore current file</button>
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
 <div class="eyebrow">Linux toolchain</div>
 <p>rust-analyzer runs in Debian. Type to see completions, press Ctrl + Space to request suggestions and choose Rust analysis to review this file. Restart analysis after installing Rust.</p>
 <button class="item" on:click={tools}>Check Rust in Debian</button>
 {#if tool}<pre class="explanation">{tool}</pre>{/if}
 <p>Install Rust and Cargo in the Linux terminal. Builds and programs have access to your Linux files and the network.</p>
 <div class="eyebrow">Keyboard shortcuts</div>
 <p>⌘↵ &nbsp; Run or stop<br/>⌘K &nbsp; Contents and search<br/>⌘B &nbsp; Toggle Explorer<br/>Ctrl + ` &nbsp; Terminal<br/>⌘J &nbsp; Toggle panel<br/>⌘S &nbsp; Save file<br/>⌘⇧F &nbsp; Format Rust<br/>⌘F &nbsp; Find in editor</p>
 <button class="item" on:click={()=>show('About')}><BookOpen/>About Oxide and the book</button>
 {:else if panel==='Dependencies'}
 <p>This project may download and compile external crates. Build scripts and programs run inside Debian with access to your Linux files.</p>
 <button class="cta" on:click={()=>{s.choices['trusted:'+s.key]='yes';run(confirmAction,true)}}>Trust this project and {confirmAction.toLowerCase()}</button>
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
