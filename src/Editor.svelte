<script lang="ts">
 import {onMount} from 'svelte'
 import {EditorView,keymap,lineNumbers,highlightActiveLine,highlightActiveLineGutter,drawSelection,highlightSpecialChars} from '@codemirror/view'
 import {EditorState} from '@codemirror/state'
 import {editorLanguage} from './languages'
 import {defaultKeymap,history,historyKeymap,indentWithTab} from '@codemirror/commands'
 import {bracketMatching,indentUnit,syntaxHighlighting,HighlightStyle,foldGutter,foldKeymap} from '@codemirror/language'
 import {openSearchPanel,searchKeymap,highlightSelectionMatches} from '@codemirror/search'
 import {acceptCompletion,closeBrackets,closeBracketsKeymap,autocompletion,completionKeymap,completeAnyWord} from '@codemirror/autocomplete'
 import {lintGutter,setDiagnostics,type Diagnostic} from '@codemirror/lint'
 import {tags as t} from '@lezer/highlight'
 import {RustAnalysis,rustCompletion,idle,type Analysis} from './analyzer'
 import type {Issue,Position} from './model'
 export let path:string
 export let online:boolean
 export let analysis:Analysis=idle
 export let file:string
 export let text:string
 export let pos:Position|undefined
 export let issues:Issue[]
 export let change:(code:string)=>void
 export let move:(p:Position,line:number,col:number)=>void
 let root:HTMLDivElement
 let view:EditorView
 const analyzer=new RustAnalysis(value=>analysis=value)
 let attached=false
 function connect(v:EditorView,enabled:boolean){
   if(enabled===attached)return
   attached=enabled
   if(enabled)void analyzer.start(v,path)
   else {analyzer.stop(v);analysis=idle}
 }
 export function retry(){if(online)void analyzer.start(view,path)}
 export function jump(from:number){
   const anchor=Math.min(from,view.state.doc.length)
   view.dispatch({selection:{anchor},effects:EditorView.scrollIntoView(anchor,{y:'center'})})
   view.focus()
 }
 $: if(view)connect(view,online&&file.endsWith('.rs'))
 const palette=HighlightStyle.define([
   {tag:t.atom,color:'#ed9d77'},{tag:t.propertyName,color:'#8fbcfc'},
   {tag:t.keyword,color:'#ed9d77'},{tag:[t.string,t.character],color:'#b2d49a'},
   {tag:[t.function(t.variableName),t.function(t.propertyName)],color:'#8fbcfc'},
   {tag:[t.number,t.bool],color:'#f3be7c'},{tag:t.comment,color:'#959dad',fontStyle:'italic'},
   {tag:[t.macroName,t.special(t.variableName)],color:'#c8a9f1'},{tag:[t.typeName,t.className],color:'#83ced2'}
 ])
 function cursor(){
   const {anchor,head}=view.state.selection.main
   const line=view.state.doc.lineAt(head)
   move({anchor,head,scroll:view.scrollDOM.scrollTop},line.number,head-line.from+1)
 }
 export function find(){openSearchPanel(view)}
 export function focus(line?:number,col=1){
   if(!view)return
   if(line){
     const l=view.state.doc.line(Math.min(view.state.doc.lines,line))
     const p=Math.min(l.to,l.from+col-1)
     view.dispatch({selection:{anchor:p},effects:EditorView.scrollIntoView(p,{y:'center'})})
   }
   view.focus()
 }
 export function insert(code:string){
    view.dispatch(view.state.replaceSelection(code))
    view.focus()
 }
 export function replace(code:string){
    view.dispatch({changes:{from:0,to:view.state.doc.length,insert:code}})
 }
 function mark(editor:EditorView,items:Issue[],live:Diagnostic[]){
   const diagnostics:Diagnostic[]=[...live]
   for(const issue of items){
     const s=issue.span
     if(!s||!(s.file_name.endsWith(file)||file.endsWith('/'+s.file_name))||s.line_start>editor.state.doc.lines)continue
     const l=editor.state.doc.line(s.line_start)
     const from=Math.min(l.to,l.from+s.column_start-1)
     if(diagnostics.some(d=>d.from===from&&(d.message===issue.summary||d.source===issue.code)))continue
     diagnostics.push({from,to:Math.min(l.to,Math.max(from+1,l.from+s.column_end-1)),severity:issue.level==='error'?'error':'warning',message:issue.summary})
   }
   editor.dispatch(setDiagnostics(editor.state,diagnostics))
 }
 $: if(view)mark(view,issues,analysis.items)
 onMount(()=>{
   const max=text.replaceAll('\r\n','\n').length
   const start=pos?.scroll||0
   view=new EditorView({parent:root,doc:text,selection:{anchor:Math.min(max,pos?.anchor||0),head:Math.min(max,pos?.head||0)},
     extensions:[analyzer.slot.of([]),lineNumbers(),highlightSpecialChars(),history(),drawSelection(),foldGutter(),lintGutter(),
       editorLanguage(file),bracketMatching(),closeBrackets(),highlightActiveLine(),highlightActiveLineGutter(),
       highlightSelectionMatches(),syntaxHighlighting(palette),EditorState.tabSize.of(4),indentUnit.of('    '),
       autocompletion({override:[file.endsWith('.rs')?rustCompletion:completeAnyWord],activateOnTyping:file.endsWith('.rs'),activateOnTypingDelay:120,maxRenderedOptions:12}),
       keymap.of([{key:'Tab',run:acceptCompletion},...closeBracketsKeymap,...defaultKeymap,...historyKeymap,...searchKeymap,...foldKeymap,...completionKeymap,indentWithTab]),
       EditorView.lineWrapping,EditorView.darkTheme.of(true),
       EditorView.contentAttributes.of({'aria-label':'Source code','spellcheck':'false','autocorrect':'off','autocapitalize':'off'}),
       EditorView.updateListener.of(u=>{if(u.docChanged){analyzer.changed();change(u.state.doc.toString())}if(u.selectionSet||u.docChanged)cursor()})
     ]})
   view.scrollDOM.addEventListener('scroll',cursor)
   view.scrollDOM.scrollTop=start
   cursor()
   return ()=>{analyzer.stop();view.destroy()}
 })
</script>
<div id="edit" bind:this={root}></div>
