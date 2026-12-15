import {Channel,invoke} from '@tauri-apps/api/core'
import {LSPClient,serverCompletionSource,hoverTooltips,type Transport} from '@codemirror/lsp-client'
import {Compartment,type Text} from '@codemirror/state'
import {type EditorView} from '@codemirror/view'
import {type Diagnostic} from '@codemirror/lint'
import {type CompletionSource,completeAnyWord} from '@codemirror/autocomplete'
import DOMPurify from 'dompurify'

type Location={line:number,character:number}
type Report={range:{start:Location,end:Location},severity?:number,code?:string|number,message:string}
type Config={uri:string,rootUri:string,options:object,cargo:boolean}
export type Analysis={state:'idle'|'starting'|'ready'|'error',detail:string,items:Diagnostic[]}
export const idle:Analysis={state:'idle',detail:'Waiting for Debian',items:[]}

function offset(doc:Text,p:Location){
  const line=doc.line(Math.max(1,Math.min(doc.lines,p.line+1)))
  return line.from+Math.max(0,Math.min(p.character,line.length))
}

export const rustCompletion:CompletionSource=async context=>{
  try{
    const result=await serverCompletionSource(context)
    if(result?.options.length)return result
  }catch{
    // An in-flight request may be cancelled during reindexing or a tab change.
  }
  return context.explicit&&!context.aborted?completeAnyWord(context):null
}

export class RustAnalysis {
  readonly slot=new Compartment()
  private session=''
  private client?:LSPClient
  private timer=0
  private current=idle
  constructor(private update:(status:Analysis)=>void){}
  private report(value:Analysis){
    this.current=value
    this.update(value)
  }
  changed(){
    if(!this.client)return
    if(this.current.items.length)this.report({...this.current,items:[]})
    clearTimeout(this.timer)
    this.timer=window.setTimeout(()=>this.client?.sync(),180)
  }
  stop(view?:EditorView){
    const session=this.session
    this.session=''
    clearTimeout(this.timer)
    if(this.client){
      if(view)view.dispatch({effects:this.slot.reconfigure([])})
      this.client.disconnect()
      this.client=undefined
    }
    if(session)void invoke('analyzer_close',{session}).catch(()=>{})
  }
  async start(view:EditorView,path:string){
    this.stop(view)
    const session=this.session=crypto.randomUUID()
    this.report({state:'starting',detail:'Starting rust-analyzer in Debian…',items:[]})
    const events=new Channel<string>()
    const handlers=new Set<(message:string)=>void>()
    const failed=(e:unknown)=>{
      if(session!==this.session)return
      this.stop(view)
      this.report({state:'error',detail:String(e),items:[]})
    }
    events.onmessage=message=>{
      if(session!==this.session)return
      if(!message)return failed('rust-analyzer disconnected. Retry to reconnect.')
      for(const listener of handlers)listener(message)
    }
    let queue=Promise.resolve()
    const transport:Transport={
      subscribe:fn=>handlers.add(fn),
      unsubscribe:fn=>handlers.delete(fn),
      send:message=>{
        queue=queue.then(async()=>{
          if(session===this.session)await invoke('analyzer_send',{session,message})
        }).catch(failed)
      }
    }
    try{
      const config=await invoke<Config>('analyzer_open',{session,path,events})
      if(session!==this.session)return
      const client=this.client=new LSPClient({
        rootUri:config.rootUri,initializationOptions:config.options,timeout:10000,
        sanitizeHTML:html=>DOMPurify.sanitize(html,{ALLOWED_TAGS:['p','b','i','strong','em','pre','code','br','ul','ol','li','span'],ALLOWED_ATTR:[]}),
        extensions:[hoverTooltips(),{clientCapabilities:{textDocument:{publishDiagnostics:{versionSupport:true}}}}],
        notificationHandlers:{
          'textDocument/publishDiagnostics':(source,params)=>{
            if(session!==this.session||decodeURI(params.uri)!==decodeURI(config.uri))return true
            const file=source.workspace.getFile(config.uri)
            if(!file||file.doc!==view.state.doc||(params.version!=null&&params.version!==file.version))return true
            const items:Diagnostic[]=params.diagnostics.map((item:Report)=>{
              const from=offset(file.doc,item.range.start)
              return {from,to:Math.max(from,offset(file.doc,item.range.end)),
                severity:item.severity===2?'warning':item.severity===3?'info':item.severity===4?'hint':'error',
                message:item.message,source:item.code?String(item.code):'rust-analyzer'}
            })
            this.report({...this.current,items})
            return true
          }
        }
      })
      client.connect(transport)
      await client.initializing
      if(session!==this.session)return
      view.dispatch({effects:this.slot.reconfigure(client.plugin(config.uri,'rust'))})
      this.report({state:'ready',detail:config.cargo?'Cargo project in Debian':'Standalone Rust file in Debian',items:[]})
    }catch(e){failed(e)}
  }
}
