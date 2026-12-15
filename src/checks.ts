import type {Issue} from './model'
import type {Diagnostic} from '@codemirror/lint'

export type CheckResult={root?:string,issues:Issue[],failure?:string,needsTrust?:boolean}
export type CheckState=CheckResult & {file:string,running?:boolean}
export const emptyCheck:CheckState={file:'',issues:[]}

export function cargoFile(path:string){
  return path.endsWith('.rs')||/(^|\/)Cargo\.toml$/.test(path)
}

// No editor state or Run history is attached to these requests. A late reply
// for a previous save must never put obsolete marks back into the document.
export class SaveChecks {
  private sequence=0
  private timer?:ReturnType<typeof setTimeout>
  private running=false
  private publish:(report:CheckState)=>void
  private check:(file:string,token:number,trusted:boolean)=>Promise<CheckResult|null>
  private cancel:()=>void
  constructor(publish:SaveChecks['publish'],check:SaveChecks['check'],cancel:()=>void){
    this.publish=publish
    this.check=check
    this.cancel=cancel
  }
  current(token:number){return token===this.sequence}
  clear(){
    clearTimeout(this.timer)
    this.sequence++
    if(this.running)this.cancel()
    this.running=false
    this.publish(emptyCheck)
  }
  schedule(file:string,trusted:boolean,delay=450){
    if(!cargoFile(file))return
    this.clear()
    const token=this.sequence
    this.timer=setTimeout(async()=>{
      this.running=true
      this.publish({file,issues:[],running:true})
      try{
        const result=await this.check(file,token,trusted)
        if(token===this.sequence)this.publish(result?{file,...result}:emptyCheck)
      }catch(e){
        if(token===this.sequence)this.publish({file,issues:[],failure:String(e)})
      }finally{if(token===this.sequence)this.running=false}
    },delay)
  }
}

export function visibleCheck(report:CheckState,path:string){
  return path&&(path===report.file||report.root==='.'||
    (report.root&&path.startsWith(report.root+'/')))?report:emptyCheck
}

export function issuePath(report:CheckState,issue:Issue){
  const file=issue.span?.file_name
  if(!file||file.startsWith('<'))return ''
  const root=report.root&&report.root!=='.'?report.root+'/':''
  const prefix='/home/oxide/workspace/'
  const full=file.startsWith('/')?file:prefix+root+file
  if(!full.startsWith(prefix)||full.split('/').includes('..'))return ''
  return full.slice(prefix.length).replace(/^(\.\/)+/,'')
}

// Cargo may emit a message once for a library and again for its test target.
// Prefer the compiler's explanation where rust-analyzer found the same issue.
export function combine(report:CheckState,path:string,text:string,live:Diagnostic[]){
  const seen=new Set<string>()
  const issues=report.issues.filter(item=>{
    const span=item.span
    if(!span&&/^(aborting due to |\d+ warnings? emitted$)/.test(item.summary))return false
    const key=JSON.stringify([item.code,item.summary,item.level,span?.file_name,span?.line_start,span?.column_start])
    if(seen.has(key))return false
    seen.add(key)
    return true
  })
  const local=issues.filter(item=>issuePath(report,item)===path&&!!path)
  const remaining=live.filter(item=>{
    const line=text.slice(0,item.from).split('\n').length
    return !local.some(other=>other.span?.line_start===line&&
      (other.summary===item.message||!!other.code&&other.code===item.source&&
        other.span.column_start===item.from-text.lastIndexOf('\n',item.from-1)))
  })
  const levels=[...issues.map(i=>i.level),...remaining.map(i=>i.severity)]
  return {issues,local,live:remaining,count:levels.length,
    errors:levels.filter(l=>l==='error').length,warnings:levels.filter(l=>l==='warning').length}
}
