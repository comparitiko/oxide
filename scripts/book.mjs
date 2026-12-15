// Compile the pinned upstream Markdown and complete exercise sources into local assets.
import fs from 'node:fs'
import path from 'node:path'
import {execFileSync} from 'node:child_process'
import MarkdownIt from 'markdown-it'
import hljs from 'highlight.js'
import {load} from 'cheerio'
import sanitize from 'sanitize-html'

const base = '.upstream-book', out = 'public/book'
const revision = execFileSync('git',['-C',base,'rev-parse','HEAD'],{encoding:'utf8'}).trim()
if (revision !== 'c976903459e37407cfa6964530ea3469957b3549') throw Error('Check out the pinned book revision before importing')
const read = file => fs.readFileSync(file,'utf8').replaceAll('\r','')
fs.mkdirSync(out,{recursive:true})
fs.cpSync(base+'/src/img',out+'/img',{recursive:true})
const license=['COPYRIGHT','LICENSE-MIT','LICENSE-APACHE'].map(f=>read(base+'/'+f)).join('\n')
const pages=[], projects={}
const md=new MarkdownIt({html:true})
const escape=md.utils.escapeHtml
const marker=/^\s*(?:\/\/|#|<!--)\s*ANCHOR(_END)?:\s*([\w-]+)/
const clean=text=>text.split('\n').filter(l=>!marker.test(l)).join('\n')
function include(value) {
 const [file,start,end]=value.split(':')
 const src=path.join(base,'src',file)
 if(!src.startsWith(base+'/listings/'))throw Error(src)
 const data=read(src).trimEnd(),lines=data.split('\n')
 let shown=clean(data)
 if(start && /^\d+$/.test(start)) shown=lines.slice(+start-1,end===undefined?+start:+end||undefined).join('\n')
 else if(start){
   let active=false
   shown=lines.filter(line=>{
     const tag=line.match(marker)
     if(tag?.[2]===start)active=!tag[1]
     return !tag && active
   }).join('\n')
   if(!shown)throw Error('Missing anchor '+value)
 }
 return {src,shown}
}
function filesAt(src) {
 const root=src.split('/').slice(0,4).join('/')
 const dir=fs.existsSync(root+'/add/Cargo.toml')?root+'/add':fs.existsSync(root+'/hello_macro/Cargo.toml')&&!fs.existsSync(root+'/pancakes')?root+'/hello_macro':root
 const files={}
 for(const f of fs.readdirSync(dir,{recursive:true})){
   if(!/\.(rs|txt|toml|html)$/.test(f)||f==='output.txt'||f.startsWith('target/'))continue
   files[f]=clean(read(dir+'/'+f)).replace(/trpl = \{ path = "[^"]+packages\/trpl" \}/,'trpl = "0.3"')
 }
 if(!files['Cargo.toml']&&files['pancakes/Cargo.toml']) files['Cargo.toml']='[workspace]\nresolver = "3"\nmembers = ["pancakes"]\ndefault-members = ["pancakes"]\n'
 return {files,key:root.split('/').slice(2).join('/'),file:path.relative(dir,src)}
}
function standalone(code,id){
 let full=code.split('\n').map(l=>l.replace(/^(\s*)#(?: |$)/,'$1')).join('\n')
 if(!/\bfn main\s*\(/.test(full)) full='fn main() {\n'+full.split('\n').map(l=>'    '+l).join('\n')+'\n}'
 const cargo='[package]\nname = "practice"\nversion = "0.1.0"\nedition = "2024"\n\n[dependencies]\n'+(/\btrpl::|extern crate trpl/.test(full)?'trpl = "0.3"\n':'')
 return {key:id,file:'src/main.rs',files:{'Cargo.toml':cargo,'src/main.rs':full+'\n'}}
}
md.renderer.rules.fence=(tokens,i,options,env)=>{
 const t=tokens[i], [lang,...flags]=t.info.trim().split(',')
 let source,code=t.content.trimEnd().replace(/\{\{#(?:rustdoc_)?include ([^}]+)\}\}/g,(_,v)=>{
   const inc=include(v);source=inc.src;return inc.shown
 })
 let ex,shown=code
 if(lang==='rust')shown=code.split('\n').filter(l=>!/^\s*#(?: |$)/.test(l)).map(l=>l.replace(/^(\s*)##/,'$1#')).join('\n')
 if(lang==='rust'||(source&&/\.(toml|rs|html)$/.test(source))){
   const idx=env.examples.length
   const project=source?filesAt(source):standalone(code,env.id+'-'+idx)
   const {file,key,files}=project
   if(!files[file]||!files['Cargo.toml'])throw Error('Missing project '+source)
   projects[key]=files
   const note=flags.includes('does_not_compile')?'Compile error expected':flags.some(f=>f.includes('panic'))?'Panic expected':flags.includes('not_desired_behavior')?'Unexpected behavior':(!source&&flags.includes('ignore'))?'Fragment':''
   const first=shown.trim().split('\n')[0]
   const line=Math.max(1,files[file].split('\n').findIndex(l=>l.trim()===first)+1)
   ex={key,file,line,note}
   env.examples.push(ex)
 }
 const html=hljs.getLanguage(lang)&&!['console','text','cmd'].includes(lang)?hljs.highlight(shown,{language:lang}).value:escape(shown)
 const label=ex?.file||(['console','cmd','powershell'].includes(lang)?'Terminal':lang==='text'?'Output':lang)
 const n=env.examples.length-1
 const action=ex?'<button data-example="'+n+'">Open in editor <span aria-hidden="true">→</span></button>':'<button data-copy="true">Copy</button>'
 return '<div class="sample"><div class="bar"><span class="filename">'+escape(label)+'</span><div class="grow"></div>'+action+'</div><pre><code>'+html+'</code></pre>'+(ex?.note?'<div class="expected">'+ex.note+'</div>':'')+'</div>\n'
}
for(const [,name,id] of read(base+'/src/SUMMARY.md').matchAll(/\[(.+?)\]\(([^)]+)\.md\)/g)){
 const [,ch,sub]=id.match(/^ch(\d+)-(\d+)/)||[]
 const page={id,title:name.replaceAll('`',''),chapter:Number(ch)||0,num:+ch?(+sub?+ch+'.'+(+sub):String(+ch)):'',examples:[]}
 let mdText=read(base+'/src/'+id+'.md').replace(/<!--[\s\S]*?-->/g,'')
 // The book uses a single Markdown footnote. Keep its external link inline.
 mdText=mdText.replace(/^\[\^siphash\]: .*$/m,'').replace('tables[^siphash]','[tables](https://en.wikipedia.org/wiki/SipHash)')
 mdText=mdText.replace(/<Listing ([^\n]*)>/g,(_,info)=>{
   const number=info.match(/number="(.*?)"/)?.[1],cap=info.match(/caption="(.*)"/)?.[1]||''
   return '\n<figure>\n\n'+(number?'<figcaption>Listing '+number+' · '+md.renderInline(cap)+'</figcaption>\n\n':'')
 }).replaceAll('</Listing>','\n</figure>\n')
 const html=sanitize(md.render(mdText,page),{
   allowedTags:[...sanitize.defaults.allowedTags,'img','button','kbd','details','summary'],
   allowedAttributes:{'*':['id','class','title','aria-hidden'],img:['src','alt','width','height'],a:['href'],button:['data-example','data-copy']},
   allowedSchemes:['https','http','mailto']
 })
 const $=load(html,null,false),used=new Set()
 $('h1,h2,h3,h4,h5').each((i,h)=>{
   const key=$(h).text().trim().toLowerCase().replace(/[^\p{L}\p{N}\s_-]/gu,'').replace(/\s/g,'-')
   let slug=key,j=1;while(used.has(slug))slug=key+'-'+(j++)
   used.add(slug);$(h).attr('id',slug)
   if(!i){$(h).addClass('title');if(page.num)$(h).prepend('<span class="num">'+page.num+'</span> ')}
 })
 $('span.filename').each((_,e)=>{if($(e).text().startsWith('Filename:')&&$(e).parent().is('p')&&$(e).parent().next().hasClass('sample'))$(e).parent().remove()})
 $('img').each((_,img)=>{
   const src=$(img).attr('src')
   if(!fs.existsSync(out+'/'+src))throw Error(src)
   $(img).attr('src','/book/'+src)
 })
 page.html=$.html()
 if(page.html.includes('{{#')||!page.html.trim())throw Error(id)
 pages.push(page)
}
const count=pages.reduce((n,p)=>n+p.examples.length,0)
console.log({revision,pages:pages.length,examples:count,projects:Object.keys(projects).length})
if(pages.length<109||count<600)throw Error('Unexpected catalog size')
fs.writeFileSync(out+'/catalog.json',JSON.stringify({revision,license,pages,projects}))
