import type {Page} from './model'

export const chatModels=['gpt-6-luna','gpt-6.2-sol','gpt-6.3-astra'] as const
export type ChatModel=typeof chatModels[number]
export type ChatPreferences={model:ChatModel,hasKey:boolean}

// Older sessions cached the entire model list returned by the account.
export function chatPreferences(saved?:{model?:string,hasKey?:boolean}):ChatPreferences{
 return {model:chatModels.find(id=>id===saved?.model)??chatModels[0],hasKey:saved?.hasKey===true}
}
export type ChatContext={page:string,title:string,text:string,file:string,source:string,selection:string,diagnostic:string}
export type Summary={thread:string,page:string,title:string,question:string,time:number,count:number}
export type Turn={id:number,question:string,model:string,answer:string|null,error:string|null,time:number}
export const labelOf=(p:Page)=>[p.num,p.title].filter(Boolean).join(' · ')

const cache=new WeakMap<Page,string>()
// Keep Rust formatting and paragraph boundaries. Never include the reader controls.
export function sectionText(page:Page){
 const cached=cache.get(page)
 if(cached)return cached
 const doc=new DOMParser().parseFromString(page.html,'text/html')
 doc.querySelectorAll('button,svg,script,style').forEach(el=>el.remove())
 doc.querySelectorAll('img').forEach(el=>el.replaceWith(el.alt))
 doc.querySelectorAll('li,tr,p,pre,h1,h2,h3,h4,br').forEach(el=>el.after('\n'))
 const text=(doc.body.textContent||'').replace(/\n{3,}/g,'\n\n').trim()||page.title
 cache.set(page,text)
 return text
}

export function bookPositions(pages:Page[]){
 let total=0
 const weights=pages.map(p=>{
   const start=total
   const words=p.html.replace(/<[^>]+>/g,' ').trim().split(/\s+/).length
   total+=words
   return {start,words}
 })
 return weights.map(({start,words})=>({base:start*100/total,width:words*100/total}))
}
